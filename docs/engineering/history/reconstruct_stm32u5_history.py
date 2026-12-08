#!/usr/bin/env python3
"""Reconstruct only the affected commit objects; publish nothing remotely."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

BASE = '4de3f13e4031d4b551e27a90fa50c4885cdc9c15'
TIP = '0b9edbefbb925905f1126bb087ccde1e6e6349dd'
BAD = 'acd30b04b9308b0d049917cbdc4256c97a7ca508'
BRANCH = 'integration/primitive-consolidation-signed'
TAG = 'archive/stm32u5-consolidation-verified'
ENV = dict(os.environ, GIT_NO_REPLACE_OBJECTS='1')
for k in ('GIT_AUTHOR_NAME','GIT_AUTHOR_EMAIL','GIT_AUTHOR_DATE',
          'GIT_COMMITTER_NAME','GIT_COMMITTER_EMAIL','GIT_COMMITTER_DATE'):
    ENV.pop(k, None)

def git(*args, data=None, env=None):
    return subprocess.run(['git', *args], input=data, stdout=subprocess.PIPE,
                          check=True, env=ENV if env is None else env).stdout

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def oid(*args):
    return git('rev-parse','--verify',*args).decode().strip()

def parse(commit):
    raw = git('cat-file','commit',commit)
    head, sep, message = raw.partition(b'\n\n')
    require(sep, f'Malformed commit: {commit}')
    fields = {}
    key = None
    for line in head.split(b'\n'):
        if line.startswith(b' '):
            require(key is not None, 'Invalid continuation')
            fields[key][-1] += b'\n' + line
        else:
            key, value = line.split(b' ',1)
            fields.setdefault(key,[]).append(value)
    for k in (b'tree',b'author',b'committer'):
        require(len(fields.get(k,[])) == 1, f'Invalid {k!r}: {commit}')
    return fields, message

def parents(fields):
    return [p.decode('ascii') for p in fields.get(b'parent',[])]

def main():
    require(len(sys.argv)==3 and sys.argv[1] in ('--plan','--execute'),
            'Usage: script --plan|--execute /absolute/path/mapping.json')
    execute = sys.argv[1]=='--execute'
    report = Path(sys.argv[2]).expanduser().resolve()
    require(not report.exists(), f'Report already exists: {report}')
    require(report.parent.is_dir(), 'Report parent directory must exist')
    root = Path(git('rev-parse','--show-toplevel').decode().strip()).resolve()
    require(not report.is_relative_to(root), 'Store report outside worktree')
    require(git('rev-parse','--is-shallow-repository').strip()==b'false', 'Shallow repository')
    require(not git('status','--porcelain'), 'Working tree not clean')
    require(oid('refs/remotes/origin/main')==BASE, 'Unexpected remote main')
    require(oid('refs/remotes/origin/integration/primitive-consolidation')==TIP, 'Unexpected remote integration')
    require(oid(f'refs/tags/{TAG}^{{commit}}')==TIP, 'Wrong archive target')
    git('verify-tag',TAG)
    remote = git('ls-remote','--exit-code','origin',f'refs/tags/{TAG}',f'refs/tags/{TAG}^{{}}').decode().splitlines()
    require(f'{oid(f"refs/tags/{TAG}")}\trefs/tags/{TAG}' in remote, 'Remote tag object differs')
    require(f'{TIP}\trefs/tags/{TAG}^{{}}' in remote, 'Remote peeled archive target differs')
    require(not git('for-each-ref','--format=%(refname)',f'refs/heads/{BRANCH}'), 'Output branch exists')
    git('merge-base','--is-ancestor',BASE,TIP)
    commits = git('rev-list','--reverse','--topo-order',f'{BASE}..{TIP}').decode().splitlines()
    require(len(commits)==57 and BAD in commits, 'Unexpected commit set')
    affected = set()
    originals = {}
    for old in commits:
        fields,msg = parse(old)
        originals[old]=(fields,msg)
        if old==BAD or any(p in affected for p in parents(fields)):
            affected.add(old)
            allowed={b'tree',b'parent',b'author',b'committer',b'gpgsig'}
            require(set(fields)<=allowed, f'Unsupported headers in {old}: {set(fields)-allowed}')
            require(re.fullmatch(rb'(.*) <([^<>]*)> (\d+ [+-]\d{4})',fields[b'author'][0]), f'Unsupported author header: {old}')
    print(f'{len(commits)} commits: {len(affected)} to reconstruct; {len(commits)-len(affected)} unchanged.',flush=True)
    for old in commits:
        print(('REBUILD ' if old in affected else 'KEEP    ')+old,flush=True)
    if not execute:
        return
    require(git('config','--get','gpg.format').strip()==b'ssh','Expected SSH signing')
    mapping={}
    rows=[]
    for old in commits:
        fields,msg=originals[old]
        pp=[mapping.get(p,p) for p in parents(fields)]
        tree=fields[b'tree'][0].decode('ascii')
        new=old
        if old in affected:
            name,email,date=re.fullmatch(rb'(.*) <([^<>]*)> (\d+ [+-]\d{4})',fields[b'author'][0]).groups()
            env=dict(ENV,GIT_AUTHOR_NAME=name.decode('utf-8'),GIT_AUTHOR_EMAIL=email.decode('utf-8'),GIT_AUTHOR_DATE=date.decode('ascii'))
            args=['commit-tree','-S',tree]
            for p in pp:
                args.extend(['-p',p])
            new=git(*args,data=msg,env=env).decode().strip()
            git('verify-commit',new)
        nf,nm=parse(new)
        require(nf[b'tree']==fields[b'tree'] and nf[b'author']==fields[b'author'] and nm==msg and parents(nf)==pp, f'Invariant failed: {old} -> {new}')
        mapping[old]=new
        rows.append(dict(original=old,replacement=new,tree=tree,original_parents=parents(fields),replacement_parents=pp,reconstructed=old in affected))
    newtip=mapping[TIP]
    actual=set(git('rev-list',f'{BASE}..{newtip}').decode().splitlines())
    require(len(set(mapping.values()))==len(commits) and actual==set(mapping.values()),'Commit-set invariant failed')
    require(oid(f'{TIP}^{{tree}}')==oid(f'{newtip}^{{tree}}'),'Tip tree differs')
    git('diff','--exit-code',TIP,newtip,'--')
    require(oid('refs/remotes/origin/main')==BASE and oid('refs/remotes/origin/integration/primitive-consolidation')==TIP,'Remote-tracking references changed')
    with report.open('x',encoding='utf-8') as f:
        json.dump(dict(base=BASE,original_tip=TIP,reconstructed_tip=newtip,offending_commit=BAD,archive=TAG,branch=BRANCH,commits=rows),f,indent=2)
        f.write('\n')
    git('update-ref',f'refs/heads/{BRANCH}',newtip,'0'*40)
    print(f'PASS: {newtip}\nLocal branch: {BRANCH}\nMapping: {report}\nNothing pushed.')

if __name__=='__main__':
    try:
        main()
    except (RuntimeError,subprocess.CalledProcessError,ValueError,OSError) as e:
        sys.exit(f'STOP: {e}')
