//! The handle between a side panel of a ticket's workspace and the tabs: dragging it, or the
//! arrow keys while it has focus, set the panel's width, and a double click restores the
//! default. The width is kept in `gui.json` for every project.

use dioxus::prelude::*;

use super::Session;
use crate::settings::{Layout, Settings};

/// The side panel a [`Splitter`] sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// The explorer, left of the handle.
    Explorer,
    /// The assistant, right of the handle.
    Assistant,
}

const KEY_STEP: i64 = 16;

impl Side {
    fn label(self) -> &'static str {
        match self {
            Self::Explorer => "Resize the explorer",
            Self::Assistant => "Resize the assistant",
        }
    }

    fn bounds(self) -> (u32, u32) {
        match self {
            Self::Explorer => Layout::EXPLORER,
            Self::Assistant => Layout::ASSISTANT,
        }
    }

    fn width(self, layout: Layout) -> u32 {
        match self {
            Self::Explorer => layout.explorer,
            Self::Assistant => layout.assistant,
        }
    }

    /// `layout` with this panel `moved` pixels wider than `from`, where a positive `moved`
    /// is a move of the handle to the right.
    fn resized(self, layout: Layout, from: u32, moved: i64) -> Layout {
        let grown = match self {
            Self::Explorer => moved,
            Self::Assistant => -moved,
        };
        let width = u32::try_from((i64::from(from) + grown).max(0)).unwrap_or(u32::MAX);
        let resized = match self {
            Self::Explorer => Layout {
                explorer: width,
                ..layout
            },
            Self::Assistant => Layout {
                assistant: width,
                ..layout
            },
        };
        resized.bounded()
    }

    fn reset(self, layout: Layout) -> Layout {
        let default = Layout::default();
        match self {
            Self::Explorer => Layout {
                explorer: default.explorer,
                ..layout
            },
            Self::Assistant => Layout {
                assistant: default.assistant,
                ..layout
            },
        }
    }
}

fn keep(layout: Layout) {
    // A width that cannot be kept still applies in this window, and an unreadable gui.json
    // shows on the screens that read it.
    if let Some(settings) = Settings::locate() {
        let _ = settings.set_layout(layout);
    }
}

/// The drag handle at the inner edge of `side`.
#[component]
pub(crate) fn Splitter(side: Side) -> Element {
    let session = use_context::<Session>();
    let mut layout = session.layout;
    // Where the drag started: the pointer's x and the panel's width.
    let mut drag = use_signal(|| None::<(f64, u32)>);
    let width = side.width(layout());
    let (minimum, maximum) = side.bounds();
    let mut finish = move || {
        if drag.take().is_some() {
            keep(layout());
        }
    };
    rsx! {
        div {
            role: "separator",
            "aria-orientation": "vertical",
            "aria-label": side.label(),
            "aria-valuenow": "{width}",
            "aria-valuemin": "{minimum}",
            "aria-valuemax": "{maximum}",
            tabindex: "0",
            title: "Drag to resize, double-click to restore",
            class: "relative z-10 w-2 -mx-1 shrink-0 cursor-col-resize hover:bg-line focus-visible:bg-line",
            onmousedown: move |event: MouseEvent| {
                event.prevent_default();
                drag.set(Some((event.client_coordinates().x, side.width(layout()))));
            },
            onmouseup: move |_| finish(),
            ondoubleclick: move |_| {
                let reset = side.reset(layout());
                layout.set(reset);
                keep(reset);
            },
            onkeydown: move |event: KeyboardEvent| {
                let moved = match event.key() {
                    Key::ArrowLeft => -KEY_STEP,
                    Key::ArrowRight => KEY_STEP,
                    _ => return,
                };
                event.prevent_default();
                let current = layout();
                let resized = side.resized(current, side.width(current), moved);
                layout.set(resized);
                keep(resized);
            },
        }
        if let Some((start, from)) = drag() {
            // Covers the window while dragging, so that the editor and the web view's text
            // selection do not take the pointer. Every way the drag can end without a mouseup
            // reaching it removes it, because a cover left behind takes every click and scroll.
            div {
                class: "fixed inset-0 z-50 cursor-col-resize select-none",
                onmousemove: move |event: MouseEvent| {
                    if event.held_buttons().is_empty() {
                        finish();
                        return;
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let moved = (event.client_coordinates().x - start).round() as i64;
                    layout.set(side.resized(layout(), from, moved));
                },
                onmouseup: move |_| finish(),
                onmousedown: move |_| finish(),
                onmouseleave: move |_| finish(),
                onwheel: move |_| finish(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Side;
    use crate::settings::Layout;

    #[test]
    fn a_drag_widens_the_panel_on_its_side_and_stops_at_its_bounds() {
        let layout = Layout {
            explorer: 300,
            assistant: 360,
        };
        assert_eq!(
            Side::Explorer.resized(layout, 300, 40),
            Layout {
                explorer: 340,
                assistant: 360
            }
        );
        assert_eq!(
            Side::Assistant.resized(layout, 360, 40),
            Layout {
                explorer: 300,
                assistant: 320
            }
        );
        assert_eq!(
            Side::Assistant.resized(layout, 360, -900),
            Layout {
                explorer: 300,
                assistant: 800
            }
        );
        assert_eq!(
            Side::Explorer.resized(layout, 300, -900),
            Layout {
                explorer: 200,
                assistant: 360
            }
        );
        assert_eq!(
            Side::Assistant.reset(Layout {
                explorer: 420,
                assistant: 700
            }),
            Layout {
                explorer: 420,
                assistant: 360
            }
        );
    }
}
