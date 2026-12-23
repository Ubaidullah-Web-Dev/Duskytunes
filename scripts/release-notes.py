#!/usr/bin/env python3
"""Print release notes from the release's exact tag, GitHub and its commit range."""
import os
import re
import subprocess
import sys


RELEASE_TAG = r'v[1-9][0-9]*\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)'


def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()


def release_notes(tag):
    if not re.fullmatch(RELEASE_TAG, tag):
        raise ValueError('Expected a canonical release tag (vMAJOR.MINOR.PATCH)')
    current = tuple(map(int, tag[1:].split('.')))
    tags = git('tag', '--list').splitlines()
    # Compare against the newest earlier release, across major lines (v2.0.0 against v1.2.0).
    earlier = [t for t in tags if re.fullmatch(RELEASE_TAG, t)
               and tuple(map(int, t[1:].split('.'))) < current]
    previous = max(earlier, key=lambda t: tuple(map(int, t[1:].split('.'))), default=None)
    repo = os.environ.get('GITHUB_REPOSITORY', 'Ubaidullah-Web-Dev/Duskytunes')
    command = ['gh', 'api', f'repos/{repo}/releases/generate-notes',
               '-f', f'tag_name={tag}', '--jq', '.body']
    if previous:
        command += ['-f', f'previous_tag_name={previous}']
    generated = subprocess.check_output(command, text=True).strip()
    changelog = git('show', f'{tag}:CHANGELOG.md')
    section = re.search(rf'^## {re.escape(tag)}(?:\s[^\n]*)?\n(.*?)(?=^## |\Z)', changelog, re.S | re.M)
    authored = section.group(1).strip() if section else ''
    changes = git('log', '--no-merges', '--format=%s (%h)', f'{previous}..{tag}' if previous else tag)
    commits = [f'- {line}' for line in changes.splitlines() if not line.startswith('release: v')]
    package = f'duskytunes-{tag[1:]}-1-x86_64.pkg.tar.zst'
    sections = [f'# Duskytunes {tag}', authored, generated]
    if commits:
        sections.append('## Changes in this push\n\n' + '\n'.join(commits))
    sections.append(f'''## Install or update (Arch / CachyOS / Dusky)

Download `{package}` and `{package}.sha256`, then:

```bash
sha256sum -c {package}.sha256
sudo pacman -U ./{package}
```

Or run the installer, which also pulls every dependency and sets up Matugen theming:

```bash
curl -fsSL https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh | bash
```

The package includes Duskytunes, duskytunesd, its browser helper (duskytunes-web), the CLI and the native window (duskytunes-ui). Its permanent
pacman epoch (every release is `1:X.Y.Z`) keeps each version an upgrade of the last.
`dusky update` can consume the same package. Independently, use **About → Check for
new version → Update** (it opens the installer in a terminal for your password).

After installing, **Quit Duskytunes and reopen it**, rather than only closing the
window, to reload the client and background daemon. Source archives and SHA-256
sidecars are attached alongside the binary package.''')
    return '\n\n'.join(s for s in sections if s) + '\n'


if __name__ == '__main__':
    print(release_notes(sys.argv[1]), end='')
