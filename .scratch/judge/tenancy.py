from lib import *
for n in ('anna', 'bob6', 'carl', 'mia'): ssh_key(n, '-t', 'ed25519')
key = lambda n: open(f'{KEYS}/{n}.pub').read().strip()
c = Case('tenancy', 2, 'Members, groups, roles, restrictions, projects, keys, moves, and a deletion, each judged by the rights at its position.')
A, DA = uid(1, 1), uid(2, 1); anna = (A, DA, 'device-anna', 'anna')
T = c.add(anna, 'tenant', 'tenant.created', {'name': 'Acme', 'protocol': 1, 'authority': pub('authority'),
    'account': {'account': A, 'kind': 'person', 'name': 'Anna', 'keys': [key('anna')]}, 'device': {'device': DA, 'key': pub('device-anna')}})
top = 'layer/' + T
def person(i, name, k):
    a = c.add(anna, 'tenant', 'account.created', {'kind': 'person', 'name': name, 'keys': [key(k)]})
    who = (a, uid(2, i), 'device-' + k, k); req = {'device': who[1], 'account': a, 'key': pub(who[2])}
    c.add(who, 'tenant', 'device.requested', req); c.add(anna, 'tenant', 'device.certified', req); return who
bob, carl, mallory = person(2, 'Bob', 'bob6'), person(3, 'Carl', 'carl'), person(4, 'Mallory', 'mia')
B, C, M = bob[0], carl[0], mallory[0]
rd = lambda role, *rights: {'role': role, 'rights': list(rights)}
c.add(anna, top, 'role.defined', rd('account', 'project-key.claim'))
c.add(anna, top, 'role.defined', rd('member', 'layer.create', 'project.create', 'layer.configure', 'exception.grant'), 'member-grants-exceptions')
c.add(anna, top, 'role.defined', rd('member', 'layer.create', 'project.create', 'layer.configure', 'project.read', 'scope.delete'))
c.add(anna, top, 'role.defined', rd('lead', 'layer.manage-members'))
c.add(bob, top, 'layer.created', {'name': 'Mine'}, 'right-missing')
L1 = c.add(anna, top, 'layer.created', {'name': 'Team A'}); L2 = c.add(anna, top, 'layer.created', {'name': 'Team B'}); a, b = 'layer/' + L1, 'layer/' + L2
c.add(anna, 'layer/' + uid(9, 9), 'layer.created', {'name': 'Nowhere'}, 'object-unknown')
# members
c.add(bob, a, 'member.added', {'account': B}, 'right-missing')
c.add(anna, a, 'member.added', {'account': uid(9, 9)}, 'object-unknown')
c.add(anna, a, 'member.added', {'account': B}); c.add(anna, a, 'member.added', {'account': B}, 'member-exists')
c.add(anna, b, 'member.added', {'account': C}); c.add(anna, b, 'member.added', {'account': M})
c.add(anna, b, 'member.removed', {'account': B}, 'member-unknown')
c.add(bob, a, 'member.added', {'account': C}, 'right-missing')
c.add(anna, a, 'role.assigned', {'role': 'boss', 'account': B}, 'role-unknown')
c.add(anna, a, 'role.assigned', {'role': 'lead', 'group': 'leads'}, 'group-unknown')
c.add(anna, a, 'group.set', {'group': 'leads', 'accounts': [B, M]})
c.add(anna, a, 'role.assigned', {'role': 'lead', 'group': 'leads'})
c.add(anna, a, 'role.assigned', {'role': 'lead', 'group': 'leads'}, 'assignment-exists')
c.add(mallory, a, 'member.added', {'account': M}, 'right-missing')          # in the group, but no member of the layer
c.add(bob, a, 'member.added', {'account': C}); c.add(bob, a, 'member.removed', {'account': C})
c.add(bob, b, 'member.added', {'account': B}, 'right-missing')              # the assignment counts below Team A only
c.add(bob, top, 'member.added', {'account': B}, 'right-missing')
# roles and groups of the path
c.add(bob, a, 'role.defined', rd('member', 'layer.create'), 'role-defined-above')
c.add(bob, a, 'role.defined', rd('account', 'project-key.claim'), 'account-role-invalid')
c.add(anna, top, 'role.defined', rd('account', 'project.read'), 'account-role-invalid')
c.add(bob, a, 'role.restricted', rd('nobody', 'project.create'), 'role-unknown')
L3 = c.add(bob, a, 'layer.created', {'name': 'Squad'}); sq = 'layer/' + L3
c.add(bob, sq, 'group.set', {'group': 'leads', 'accounts': [B]}, 'group-defined-above')
c.add(bob, a, 'role.restricted', rd('member', 'project.create'))
c.add(bob, sq, 'project.created', {'name': 'Shop'}, 'right-missing')
c.add(bob, a, 'role.restricted', rd('member'))
P = c.add(bob, sq, 'project.created', {'name': 'Shop'}); p = 'layer/' + P
# keys
c.add(bob, p, 'project.renamed', {'key': 'shop'}, 'project-key-unclaimed')
c.add(bob, 'tenant', 'project-key.claimed', {'key': 'shop', 'project': P})
c.add(mallory, 'tenant', 'project-key.claimed', {'key': 'shop', 'project': uid(9, 1)}, 'project-key-taken')
c.add(bob, p, 'project.renamed', {'key': 'shop'})
c.add(bob, p, 'layer.renamed', {'name': 'Shop'}, 'scope-mismatch'); c.add(bob, a, 'project.renamed', {'name': 'Team'}, 'scope-mismatch')
c.add(bob, p, 'layer.created', {'name': 'Below'}, 'project-leaf'); c.add(bob, p, 'project.created', {'name': 'Below'}, 'project-leaf')
c.add(carl, p, 'project.renamed', {'name': 'Hijacked'}, 'right-missing')
c.add(anna, top, 'role.defined', rd('account'))
c.add(mallory, 'tenant', 'project-key.claimed', {'key': 'api', 'project': P}, 'right-missing')
# extensions
c.add(bob, 'project/' + P, 'x-note', {'text': 'note'}); c.add(carl, 'project/' + P, 'x-note', {}, 'right-missing')
c.add(bob, 'project/' + L1, 'x-note', {}, 'object-unknown')
# moves: Mallory cannot disturb the move of the project from Squad to Team B
c.add(bob, sq, 'layer.moved', {'layer': P, 'parent': L3, 'reason': 'No change'}, 'layer-same')
c.add(bob, a, 'layer.moved', {'layer': P, 'parent': L2, 'reason': 'Not its parent'}, 'layer-unknown')
c.add(carl, b, 'layer.arrived', {'layer': P, 'kind': 'project', 'from': L3})   # too early: stays an arrival
c.add(bob, sq, 'layer.moved', {'layer': P, 'parent': L2, 'reason': 'Team B owns the shop'})
c.add(bob, sq, 'layer.moved', {'layer': P, 'parent': L1, 'reason': 'Changed my mind'}, 'layer-unknown')
L4 = c.add(mallory, b, 'layer.created', {'name': 'Trap'}); trap = 'layer/' + L4
c.add(mallory, trap, 'layer.arrived', {'layer': P, 'kind': 'project', 'from': L3})
c.add(carl, p, 'project.renamed', {'name': 'Too early'}, 'right-missing')
c.add(carl, b, 'layer.arrived', {'layer': P, 'kind': 'layer', 'from': L3})
c.add(carl, p, 'project.renamed', {'name': 'Too early'}, 'right-missing')
c.add(carl, b, 'layer.arrived', {'layer': P, 'kind': 'project', 'from': L1})
c.add(carl, p, 'project.renamed', {'name': 'Too early'}, 'right-missing')
c.add(carl, b, 'layer.arrived', {'layer': P, 'kind': 'project', 'from': L3})
c.add(carl, p, 'project.renamed', {'name': 'Webshop'}); c.add(bob, p, 'project.renamed', {'name': 'Lost'}, 'right-missing')
c.add(anna, a, 'layer.arrived', {'layer': L1, 'kind': 'layer', 'from': T}, 'layer-cycle')
c.add(anna, sq, 'layer.arrived', {'layer': L1, 'kind': 'layer', 'from': T}, 'layer-cycle')
c.add(anna, a, 'layer.arrived', {'layer': L2, 'kind': 'layer', 'from': T}, 'move-missing')
# the top layer stays managed
c.add(anna, top, 'member.removed', {'account': A}, 'last-manager'); c.add(anna, top, 'role.removed', {'role': 'owner'}, 'last-manager')
c.add(anna, top, 'role.unassigned', {'role': 'owner', 'account': A}, 'last-manager')
c.add(anna, top, 'role.unassigned', {'role': 'owner', 'account': B}, 'assignment-unknown')
c.add(anna, top, 'group.removed', {'group': 'leads'}, 'group-unknown'); c.add(bob, a, 'role.removed', {'role': 'lead'}, 'role-unknown')
# deleting
c.add(anna, b, 'scope.deleted', {'scope': 'layer/' + L4, 'reason': 'x'}, 'scope-mismatch')
c.add(anna, top, 'scope.deleted', {'scope': 'project/' + P, 'reason': 'x'}, 'object-unknown')
c.add(bob, b, 'scope.deleted', {'scope': 'project/' + P, 'reason': 'x'}, 'right-missing')
c.add(carl, b, 'scope.deleted', {'scope': 'project/' + P, 'reason': 'The customer asked for it'})
c.add(carl, p, 'project.renamed', {'name': 'Again'}, 'scope-deleted'); c.add(carl, 'project/' + P, 'x-note', {}, 'scope-deleted')
c.add(carl, b, 'scope.deleted', {'scope': 'project/' + P, 'reason': 'x'}, 'scope-deleted')
c.add(anna, 'tenant', 'protocol.changed', {'protocol': 1}, 'protocol-not-raised')
c.add(bob, 'tenant', 'protocol.changed', {'protocol': 2}, 'right-missing')
person_state = lambda w, n: {'account': w[0], 'kind': 'person', 'name': n, 'active': True, 'keys': [key(w[3])], 'devices': {w[1]: {'key': pub(w[2]), 'certified': True}}}
c.write(accounts={w[0]: person_state(w, n) for w, n in ((anna, 'Anna'), (bob, 'Bob'), (carl, 'Carl'), (mallory, 'Mallory'))},
 layers={T: layer(T, 'tenant', 'Acme', protocol=1, authority=pub('authority'), members=[A], assignments=[{'role': 'owner', 'account': A}],
   roles={'owner': RIGHTS, 'account': [], 'member': ['layer.create', 'project.create', 'layer.configure', 'project.read', 'scope.delete'], 'lead': ['layer.manage-members']}) | {'project-keys': {'shop': P}},
  L1: layer(L1, 'layer', 'Team A', T, members=[B], groups={'leads': [B, M]}, assignments=[{'role': 'lead', 'group': 'leads'}]),
  L2: layer(L2, 'layer', 'Team B', T, members=sorted([C, M])), L3: layer(L3, 'layer', 'Squad', L1), L4: layer(L4, 'layer', 'Trap', L2),
  P: {'layer': P, 'kind': 'project', 'key': 'shop', 'parent': L2, 'deleted': True}})
