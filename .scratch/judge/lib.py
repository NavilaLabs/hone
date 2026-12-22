"""Writes the test cases of schemas/tests/judge/ with real signatures, without hone's code:
devices and the authority sign with the Python package `cryptography`, accounts with ssh-keygen."""
import base64, copy, hashlib, json, os, struct, subprocess, tempfile
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
HERE = os.path.dirname(os.path.abspath(__file__)); KEYS = HERE + '/keys'
b64 = lambda b: base64.b64encode(b).decode()
canon = lambda d: json.dumps(d, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()
def raw(seed):
    k = Ed25519PrivateKey.from_private_bytes(hashlib.sha256(seed.encode()).digest())
    return k, k.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
def pub(seed): return b64(raw(seed)[1])
def ed(seed, message): return {'algorithm': 'ed25519', 'value': b64(raw(seed)[0].sign(message))}
def ssh_key(name, *args):
    os.makedirs(KEYS, exist_ok=True); path = f'{KEYS}/{name}'
    if not os.path.exists(path):
        subprocess.run(['ssh-keygen', '-q', *args, '-N', '', '-C', '', '-f', path], check=True)
    return open(path + '.pub').read().strip()
def s(b): return struct.pack('>I', len(b)) + b
SK = b'sk-ssh-ed25519@openssh.com'
def sk_blob(seed): return s(SK) + s(raw(seed)[1]) + s(b'ssh:')
def sk_key(seed): return SK.decode() + ' ' + b64(sk_blob(seed))
def sk_sign(seed, message, flags=1, namespace=b'hone'):
    signed = b'SSHSIG' + s(namespace) + s(b'') + s(b'sha512') + s(hashlib.sha512(message).digest())
    tail = bytes([flags]) + struct.pack('>I', 7)
    sig = raw(seed)[0].sign(hashlib.sha256(b'ssh:').digest() + tail + hashlib.sha256(signed).digest())
    return b'SSHSIG' + struct.pack('>I', 1) + s(sk_blob(seed)) + s(namespace) + s(b'') + s(b'sha512') + s(s(SK) + s(sig) + tail)
def ssh_sign(name, message, namespace='hone', hash='sha512'):
    if name.startswith('sk'): 
        return {'algorithm': SK.decode(), 'value': b64(sk_sign(name.removesuffix('-untouched'), message, 0 if name.endswith('-untouched') else 1))}
    out = subprocess.run(['ssh-keygen', '-q', '-Y', 'sign', '-f', f'{KEYS}/{name}', '-n', namespace, '-O', f'hashalg={hash}'], input=message, capture_output=True, check=True).stdout.decode()
    value = ''.join(l for l in out.splitlines() if not l.startswith('-----'))
    return {'algorithm': open(f'{KEYS}/{name}.pub').read().split()[0], 'value': value}
WEIGHT = set('''tenant.created account.created account.deactivated account.reactivated key.registered key.revoked device.requested
device.certified device.revoked authority.changed protocol.changed layer.configured layer.moved layer.arrived member.added member.removed
group.set group.removed role.defined role.removed role.restricted role.assigned role.unassigned scope.deleted'''.split())
def uid(kind, n): return f'019b2c{kind:02x}-0000-7000-8000-{n:012x}'
class Case:
    def __init__(self, name, series, description):
        self.name, self.series, self.description, self.events, self.n = name, series, description, [], 0
        self.authority = 'authority'
    def id(self): self.n += 1; return uid(0x80 + self.series, self.n)
    def add(self, who, scope, type_, payload, code=None, id=None, agent=None, account_key=None, account=None, device=None,
            device_seed=None, authority=None, weight=None, namespace='hone', hash='sha512', tamper=None, extra=None):
        """`who` is (account, device, device seed, SSH key)."""
        position = len(self.events) + 1
        event = {'id': id or self.id(), 'scope': scope, 'type': type_, 'account': account or who[0]}
        if agent: event['agent'] = agent
        event['device'] = device or who[1]; event['payload'] = payload
        if extra: event.update(extra)
        message = canon(event)
        sigs = {'device': ed(device_seed or who[2], message)}
        if (type_ in WEIGHT) if weight is None else weight:
            sigs['account'] = ssh_sign(account_key or who[3], message, namespace, hash)
        if authority is not False and (type_ in ('tenant.created', 'device.certified', 'authority.changed') or authority):
            sigs['authority'] = ed(authority or self.authority, message)
        event['signatures'] = sigs
        if tamper: tamper(event)
        entry = {'position': position, 'time': f'2026-12-21T{12 + position // 60:02}:{position % 60:02}:00.000Z',
                 'verdict': 'rejected' if code else 'accepted'}
        if code: entry['code'] = code
        entry['event'] = event; self.events.append(entry)
        return event['id']
    def write(self, **states):
        out = {'description': self.description, 'events': self.events, **states}
        path = f'{HERE}/../../schemas/tests/judge/{self.name}.json'
        json.dump(out, open(path, 'w'), indent=2, ensure_ascii=False)
RIGHTS = '''account.create account.manage layer.read layer.create layer.configure layer.manage-members plugin.approve exception.grant
project.create project.read project-key.claim ticket.create ticket.edit ticket.move ticket.extend ticket.switch-profile ticket.update-configuration
time.record step.complete step.skip variant.approve document.create document.edit document.approve comment.write question.ask question.move
page.copy session.write change.record code.approve check.record scope.delete checkpoint.provide'''.split()
def layer(id, kind, name, parent=None, **k):
    d = {'layer': id, 'kind': kind, 'name': name}
    if parent: d['parent'] = parent
    d |= {'configuration': {}, 'members': [], 'groups': {}, 'roles': {}, 'restrictions': {}, 'assignments': []}
    d |= k; return d
