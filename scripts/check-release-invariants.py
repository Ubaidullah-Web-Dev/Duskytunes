#!/usr/bin/env python3
"""Check release identity, not source spelling.

Builds, runtime smoke checks and behavioral tests cover implementation behavior;
matching comments, UI copy or function bodies cannot prove those contracts.
"""
from pathlib import Path
import re
import tomllib
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]


def read(rel):
    return (root / rel).read_text()


def req(ok, msg):
    if not ok:
        raise SystemExit(f'release invariant failed: {msg}')


cargo = tomllib.loads(read('Cargo.toml'))
lock = tomllib.loads(read('Cargo.lock'))
version = cargo['workspace']['package']['version']
req(re.fullmatch(r'[1-9][0-9]*\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', version),
    'workspace version is not a release version (MAJOR.MINOR.PATCH, MAJOR >= 1, no leading zeroes)')
locked = {package['name']: package['version'] for package in lock['package']}
for member in cargo['workspace']['members']:
    manifest = tomllib.loads(read(f'{member}/Cargo.toml'))['package']
    member_version = manifest.get('version')
    if isinstance(member_version, dict) and member_version.get('workspace'):
        req(locked.get(manifest['name']) == version,
            f'Cargo.lock {manifest["name"]} version does not match {version}')

appstream = ET.fromstring(read('packaging/linux/dev.dusky.duskytunes.metainfo.xml'))
req(appstream.find('releases/release').get('version') == version,
    'AppStream release version does not match workspace')
arch = read('packaging/arch/PKGBUILD')
req(re.search(rf'^pkgver={re.escape(version)}$', arch, re.M),
    'Arch package version does not match workspace')
req(re.search(r'^pkgrel=1$', arch, re.M), 'release asset contract requires pkgrel=1')
req(re.search(r'^epoch=1$', arch, re.M),
    'release asset contract requires epoch=1 (every installed package is 1:X.Y.Z)')

print(f'Release invariants v{version}: OK')
