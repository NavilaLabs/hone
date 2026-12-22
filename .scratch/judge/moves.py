from lib import *
key = lambda n: open(f'{KEYS}/{n}.pub').read().strip()
c = Case('moves', 3, 'Layers move across branches, so that a member of one branch alone cannot see every creation, right, or arrival; every verdict of the whole history still follows.')
A, DA = uid(1, 1), uid(2, 1); anna = (A, DA, 'device-anna', 'anna')
T = c.add(anna, 'tenant', 'tenant.created', {'name': 'Acme', 'protocol': 1, 'authority': pub('authority'),
    'account': {'account': A, 'kind': 'person', 'name': 'Anna', 'keys': [key('anna')]}, 'device': {'device': DA, 'key': pub('device-anna')}})
top = 'layer/' + T
def person(i, name, k):
    a = c.add(anna, 'tenant', 'account.created', {'kind': 'person', 'name': name, 'keys': [key(k)]})
    who = (a, uid(2, i), 'device-' + k, k); req = {'device': who[1], 'account': a, 'key': pub(who[2])}
    c.add(who, 'tenant', 'device.requested', req); c.add(anna, 'tenant', 'device.certified', req); return who
bob, carl = person(2, 'Bob', 'bob6'), person(3, 'Carl', 'carl')
new = lambda name, at: c.add(anna, 'layer/' + at, 'layer.created', {'name': name})
def move(layer, a, b):
    c.add(anna, 'layer/' + a, 'layer.moved', {'layer': layer, 'parent': b, 'reason': 'Reorganized'})
    c.add(anna, 'layer/' + b, 'layer.arrived', {'layer': layer, 'kind': 'layer', 'from': a})
L1, L2 = new('Team A', T), new('Team B', T)
c.add(anna, 'layer/' + L1, 'member.added', {'account': bob[0]}); c.add(anna, 'layer/' + L2, 'member.added', {'account': carl[0]})
c.add(anna, 'layer/' + L1, 'role.defined', {'role': 'member', 'rights': ['project.create']})
# Tools goes from the top layer through Team A to Team B; Bob writes in it by a role of Team A.
tools = new('Tools', T); move(tools, T, L1)
web = c.add(bob, 'layer/' + tools, 'project.created', {'name': 'Web'})
c.add(carl, 'layer/' + tools, 'project.created', {'name': 'Mine'}, 'right-missing')
move(tools, L1, L2)
c.add(bob, 'layer/' + tools, 'project.created', {'name': 'Late'}, 'right-missing')
# Squad was created in Team A, comes to Team B, and goes on below it.
squad = new('Squad', L1); cell = new('Cell', L2); move(squad, L1, L2); move(squad, L2, cell)
c.add(anna, 'layer/' + cell, 'layer.arrived', {'layer': squad, 'kind': 'layer', 'from': L2}, 'move-missing')
state = lambda w, n: {'account': w[0], 'kind': 'person', 'name': n, 'active': True, 'keys': [key(w[3])], 'devices': {w[1]: {'key': pub(w[2]), 'certified': True}}}
c.write(accounts={w[0]: state(w, n) for w, n in ((anna, 'Anna'), (bob, 'Bob'), (carl, 'Carl'))},
 layers={T: layer(T, 'tenant', 'Acme', protocol=1, authority=pub('authority'), members=[A], roles={'owner': RIGHTS}, assignments=[{'role': 'owner', 'account': A}]) | {'project-keys': {}},
  L1: layer(L1, 'layer', 'Team A', T, members=[bob[0]], roles={'member': ['project.create']}), L2: layer(L2, 'layer', 'Team B', T, members=[carl[0]]),
  tools: layer(tools, 'layer', 'Tools', L2), web: layer(web, 'project', 'Web', tools), squad: layer(squad, 'layer', 'Squad', cell), cell: layer(cell, 'layer', 'Cell', L2)})
