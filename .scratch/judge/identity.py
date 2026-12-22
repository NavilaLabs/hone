from lib import *
ssh_key('anna', '-t', 'ed25519'); ssh_key('bob', '-t', 'mldsa44-ed25519'); ssh_key('carol', '-t', 'ecdsa', '-b', '384')
ssh_key('dan', '-t', 'rsa', '-b', '3072'); ssh_key('anna-2', '-t', 'ed25519'); ssh_key('weak', '-t', 'rsa', '-b', '2048'); ssh_key('stranger', '-t', 'ed25519')
key = lambda n: open(f'{KEYS}/{n}.pub').read().strip()
c = Case('identity', 1, 'Every key type signs; signatures, devices, certificates, keys, and accounts are judged at each position.')
A, DA = uid(1, 1), uid(2, 1); anna = (A, DA, 'device-anna', 'anna')
T = c.add(anna, 'tenant', 'tenant.created', {'name': 'Acme', 'protocol': 1, 'authority': pub('authority'),
    'account': {'account': A, 'kind': 'person', 'name': 'Anna', 'keys': [key('anna')]}, 'device': {'device': DA, 'key': pub('device-anna')}})
top = 'layer/' + T
people = {}
for i, (name, k) in enumerate([('bob', key('bob')), ('carol', key('carol')), ('dan', key('dan')), ('eve', sk_key('sk-eve'))], 2):
    acc = c.add(anna, 'tenant', 'account.created', {'kind': 'person', 'name': name.capitalize(), 'keys': [k]})
    dev = uid(2, i); who = people[name] = (acc, dev, 'device-' + name, 'sk-eve' if name == 'eve' else name)
    req = {'device': dev, 'account': acc, 'key': pub('device-' + name)}
    if name == 'bob':
        c.add(who, 'tenant', 'account.renamed', {'account': acc, 'name': 'Too early'}, 'device-unknown')
    c.add(who, 'tenant', 'device.requested', req)
    if name == 'bob':
        c.add(who, 'tenant', 'account.renamed', {'account': acc, 'name': 'Too early'}, 'device-unknown')
        c.add(anna, 'tenant', 'device.certified', req, 'signature-invalid', authority='device-anna')
        c.add(anna, 'tenant', 'device.certified', req, 'signature-invalid', authority=False)
        c.add(anna, 'tenant', 'device.certified', {**req, 'account': A}, 'certificate-mismatch')
        c.add(anna, 'tenant', 'device.certified', {**req, 'key': pub('other')}, 'certificate-mismatch')
        c.add(who, 'tenant', 'device.requested', req, 'device-taken')
    c.add(anna, 'tenant', 'device.certified', req)
bob, carol, dan, eve = (people[n] for n in ('bob', 'carol', 'dan', 'eve'))
ren = lambda who, name='New name': {'account': who[0], 'name': name}
# writers
c.add(bob, 'tenant', 'account.renamed', ren(bob, 'Bob Builder'))
c.add(bob, 'tenant', 'account.renamed', ren(carol), 'right-missing')
c.add(anna, 'tenant', 'account.renamed', ren(carol, 'Caroline'))
c.add(bob, 'tenant', 'account.renamed', ren(bob), 'signature-invalid', device_seed='device-anna')
c.add(bob, 'tenant', 'account.renamed', ren(bob), 'signature-invalid', tamper=lambda e: e['payload'].update(name='Forged'))
c.add(bob, 'tenant', 'account.renamed', ren(carol), 'device-foreign', account=carol[0])
c.add(bob, 'tenant', 'account.renamed', ren(bob), 'device-unknown', device=uid(2, 99))
c.add(bob, 'tenant', 'account.renamed', ren(bob, 'Bob by agent'), agent={'product': 'Claude Code'})
# weight
reg = lambda who, k: {'account': who[0], 'key': k}
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'account-signature-missing', weight=False)
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'key-unknown', account_key='stranger')
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'signature-invalid', namespace='file')
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'signature-invalid', hash='sha256')
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'signature-invalid', tamper=lambda e: e['signatures']['account'].update(algorithm='ssh-rsa'))
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')), 'agent-not-allowed', agent={'product': 'Claude Code'})
c.add(anna, 'tenant', 'key.registered', reg(anna, key('weak')), 'key-invalid')
blob = key('anna-2').split()[1]
c.add(anna, 'tenant', 'key.registered', reg(anna, 'ssh-rsa ' + blob), 'key-invalid')
c.add(anna, 'tenant', 'key.registered', reg(anna, key('bob')), 'key-taken')
c.add(anna, 'tenant', 'key.registered', reg(anna, key('anna-2')))
c.add(anna, 'tenant', 'key.revoked', reg(anna, key('anna')), account_key='anna-2')
c.add(anna, 'tenant', 'account.deactivated', {'account': dan[0]}, 'key-unknown')
anna = anna[:3] + ('anna-2',)
c.add(anna, 'tenant', 'key.revoked', reg(anna, key('anna')), 'key-unregistered')
c.add(anna, 'tenant', 'key.revoked', reg(anna, key('anna-2')), 'last-manager')
# the security key must be touched
spare = {'device': uid(2, 20), 'account': eve[0], 'key': pub('spare')}
c.add((eve[0], spare['device'], 'spare', 'sk-eve-untouched'), 'tenant', 'device.requested', spare, 'signature-invalid')
c.add((eve[0], spare['device'], 'spare', 'sk-eve'), 'tenant', 'device.requested', spare)
c.add((eve[0], uid(2, 21), 'spare', 'sk-eve'), 'tenant', 'device.requested', spare, 'device-unknown')
# others' accounts and devices
c.add(carol, 'tenant', 'account.created', {'kind': 'bot', 'name': 'Bot', 'keys': [key('stranger')]}, 'right-missing')
c.add(carol, 'tenant', 'device.revoked', {'device': bob[1]}, 'right-missing')
c.add(carol, 'tenant', 'key.registered', reg(bob, key('stranger')), 'right-missing')
c.add(anna, 'tenant', 'account.deactivated', {'account': uid(1, 77)}, 'object-unknown')
c.add(anna, 'tenant', 'device.revoked', {'device': uid(2, 77)}, 'object-unknown')
c.add(dan, 'tenant', 'device.revoked', {'device': dan[1], 'reason': 'Lost'})
c.add(anna, 'tenant', 'key.revoked', reg(dan, key('dan')))
c.add(dan, 'tenant', 'account.renamed', ren(dan), 'device-revoked')
c.add(anna, 'tenant', 'device.certified', {'device': dan[1], 'account': dan[0], 'key': pub('device-dan')}, 'device-revoked')
c.add(anna, 'tenant', 'account.deactivated', {'account': bob[0]})
c.add(bob, 'tenant', 'account.renamed', ren(bob), 'account-deactivated')
c.add(anna, 'tenant', 'account.reactivated', {'account': bob[0]})
c.add(bob, 'tenant', 'account.renamed', ren(bob, 'Bob is back'))
c.add(anna, 'tenant', 'account.deactivated', {'account': A}, 'last-manager')
# authority
c.add(anna, 'tenant', 'authority.changed', {'key': pub('authority-2')}, 'signature-invalid', authority='authority-2')
c.add(anna, 'tenant', 'authority.changed', {'key': pub('authority-2')}); c.authority = 'authority-2'
c.add(anna, 'tenant', 'device.certified', spare, 'signature-invalid', authority='authority')
c.add(anna, 'tenant', 'device.certified', spare)
# envelope, scope, IDs
c.add(anna, 'tenant', 'account.renamed', {'account': A}, 'invalid-payload')
c.add(anna, 'tenant', 'account.painted', {}, 'type-unknown')
c.add(anna, top, 'account.renamed', ren(anna), 'scope-mismatch')
c.add(anna, 'tenant', 'layer.created', {'name': 'Team'}, 'scope-mismatch')
c.add(anna, 'tenant', 'x-note', {'text': 'member of the top layer'})
c.add(bob, 'tenant', 'x-note', {}, 'right-missing')
c.add(anna, 'tenant', 'x-note', {}, 'id-taken', id=A)
again = copy.deepcopy(c.events[0]['event']['payload']); again['account']['account'] = uid(1, 50); again['device']['device'] = uid(2, 50)
c.add((uid(1, 50), uid(2, 50), 'device-anna', 'anna'), 'tenant', 'tenant.created', again, 'tenant-exists')
c.add(bob, 'layer/' + bob[0], 'x-note', {'text': 'in the own personal layer'})
c.add(anna, 'layer/' + bob[0], 'x-note', {}, 'right-missing')
c.add(anna, 'layer/' + bob[0], 'role.defined', {'role': 'mine', 'rights': []}, 'scope-mismatch')
def acc(who, name, keys, **devices): return {'account': who[0], 'kind': 'person', 'name': name, 'active': True, 'keys': keys, 'devices': devices.get('d', {who[1]: {'key': pub(who[2]), 'certified': True}})}
c.write(accounts={A: acc(anna, 'Anna', [key('anna-2')]), bob[0]: acc(bob, 'Bob is back', [key('bob')]), carol[0]: acc(carol, 'Caroline', [key('carol')]),
    dan[0]: acc(dan, 'Dan', [], d={}), eve[0]: acc(eve, 'Eve', [sk_key('sk-eve')], d={eve[1]: {'key': pub('device-eve'), 'certified': True}, spare['device']: {'key': pub('spare'), 'certified': True}})},
  layers={T: layer(T, 'tenant', 'Acme', protocol=1, authority=pub('authority-2'), members=[A], roles={'owner': RIGHTS}, assignments=[{'role': 'owner', 'account': A}]) | {'project-keys': {}}})
