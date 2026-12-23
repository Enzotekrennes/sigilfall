"""Rewrite the Windows part of the release notes dist generates.

Reads the notes on standard input and writes them on standard output, with
the PowerShell section replaced by WINDOWS_SECTION. dist 0.34 always writes
that section when the PowerShell installer is enabled, and its one-line
command (download and run in one go, execution policy bypassed) is blocked by
Windows Defender as a suspicious command line.

Used by .github/workflows/release.yml: in `plan`, so notes that cannot be
rewritten stop a release before anything is built, and in `host`, to publish.
Exits with an error, and writes nothing, if the section is not there exactly
once or if the blocked command is still somewhere in the notes.
"""

import re
import sys

# The heading and the code block dist writes, up to the next section.
POWERSHELL_SECTION = re.compile(
    r"### Install prebuilt binaries via powershell script\n\n```sh\n.*?\n```\n",
    re.DOTALL,
)

# What makes the command look like malware: neither may be published.
BLOCKED_COMMAND = re.compile(r"ExecutionPolicy\s+Bypass|\|\s*iex\b", re.IGNORECASE)

WINDOWS_SECTION = """\
### On Windows

[Play in your browser](https://enzotekrennes.github.io/sigilfall/web/), with \
nothing to install, or download one of these files below:

- `sigilfall-x86_64-pc-windows-msvc.msi`: the installer;
- `sigilfall-x86_64-pc-windows-msvc.zip`: extract it and run `sigilfall.exe` \
from a terminal.

Windows may warn about the program, as it is not code-signed: see \
[the installation page](https://enzotekrennes.github.io/sigilfall/install/).
"""


def rewrite(notes: str) -> str:
    """Return `notes` with the PowerShell section replaced.

    Raises ValueError if the section is not found exactly once, or if the
    blocked command remains elsewhere.
    """
    # A function, so the replacement is never read as a regex template.
    rewritten, count = POWERSHELL_SECTION.subn(lambda _: WINDOWS_SECTION, notes)
    if count != 1:
        raise ValueError(
            f"expected one PowerShell section, found {count}: "
            "has dist changed the wording of its notes?"
        )
    if BLOCKED_COMMAND.search(rewritten):
        raise ValueError("the command Windows Defender blocks is still in the notes")
    return rewritten


def main() -> None:
    """Rewrite standard input to standard output, as UTF-8 with LF endings."""
    notes = sys.stdin.buffer.read().decode("utf-8").replace("\r\n", "\n")
    try:
        rewritten = rewrite(notes)
    except ValueError as error:
        sys.exit(f"release notes: {error}")
    sys.stdout.buffer.write(rewritten.encode("utf-8"))


if __name__ == "__main__":
    main()
