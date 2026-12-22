import sys
st="crates/hone-store/src/"; sv="crates/hone-server/src/"
M={
"1":[
("settled-ignores-condition",st+"file.rs","        && !settled\n",""),
("local-ignores-replica",st+"file.rs","if replica(transaction)?.is_some() {\n                return Err(StoreError::HandedOver);","if false {\n                return Err(StoreError::HandedOver);"),
("lost-scope-stays",st+"replica.rs",'for table in ["records", "arriving"] {','for table in ["arriving"] {'),
("lost-scope-in-wal",st+"replica.rs","""            Ok((true, false))
        })?;
        if forgotten {
            self.empty_write_ahead_log()?;
        }""","""            Ok((true, false))
        })?;
        let _ = forgotten;"""),
("gained-not-collected",st+"replica.rs","(copy.stage == Stage::Partial && copy.through > 0).then_some(0)","(copy.stage == Stage::Partial && copy.through > 0 && false).then_some(0)"),
("no-begin-again",st+"replica.rs","SET insertions = insertions + 1","SET insertions = insertions + 0"),
("complete-too-early",st+"replica.rs","if least_arrived(transaction)? == Some(copy.through.cast_signed()) {","if true {"),
("batch-size",st+"file.rs"," || size > LARGEST_BATCH",""),
],
"2":[
("reopen-closes",st+"file.rs","options.append(true).create_new(true);","options.append(true).create(true);"),
("announce-any-key",sv+"routes.rs","if !key.is_some_and(|key| server.config.creators.contains(&key)) {","if key.is_none() {"),
("message-without-server",st+"wire.rs",'''        "purpose": "hone history",
        "server": server,''','''        "purpose": "hone history",
        "server": server.len().min(0),'''),
("part-unchecked",sv+"arrivals.rs","if known.parts[known.taken] != hash {","if false {"),
("exists-is-complete",sv+"arrivals.rs","if Arrival::origin(&path)? == Some(announcement) {","if true {"),
("erased-anywhere",sv+"arrivals.rs","if record.event.is_none() && !deleted(record.scope) {","if false {"),
("created-again",sv+"tenants.rs","&& node.layer(event.id()).is_none()",""),
("latest-unchecked",sv+"tenants.rs",".is_some_and(|record| record.hash == hash)",".is_some()"),
("time-back",st+"arrival.rs","if time.is_some_and(|time| record.time < time) {","if false {"),
],
"3":[
("open-end-unfreezes",st+"departure.rs","Err(_) if !open => file.stay()?","Err(_) => file.stay()?"),
("declined-always-certain",st+"departure.rs","if !open || matches!(code.as_str(), \"tenant-exists\" | \"rejected\")","if true || open"),
("last-part-not-open",st+"departure.rs","*open |= index + 1 == starts.len();",""),
("contents-stay",st+"departure.rs","UPDATE contents SET outgoing = 1","UPDATE contents SET outgoing = 0"),
("no-lock",st+"remote.rs","Ok(file) if file.try_lock().is_ok() => {","Ok(file) => {"),
("send-before-fetch",st+"remote.rs","for beginning in [self.ask().await, self.fetch_once().await] {","for beginning in [self.ask().await] {"),
("dismiss-waiting",st+"outbox.rs","if holds && unsettled.refusal.is_some() {","if holds {"),
("positioned-leaves-early",st+"outbox.rs","WHERE positioned <= (SELECT through FROM replica)","WHERE positioned IS NOT NULL"),
("content-unverified-hash",st+"api.rs","Ok(content) if Hash::of(&content) == hash => Ok(Some(content)),","Ok(content) => Ok(Some(content)),"),
]}
slot,cmd=sys.argv[1:3]
if cmd=="list":
    print("\n".join(m[0] for m in M[slot]))
else:
    n,w=sys.argv[3:5]; m=next(m for m in M[slot] if m[0]==n); p=w+"/"+m[1]; s=open(p).read()
    if s.count(m[2])!=1: print(n,"count",s.count(m[2])); sys.exit(1)
    open(p,"w").write(s.replace(m[2],m[3]))
