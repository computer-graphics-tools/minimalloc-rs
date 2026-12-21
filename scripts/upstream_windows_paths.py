"""Pytest plugin for upstream's test_cli.py on Windows.

The tests build commands with temp paths and split them with POSIX
`shlex.split`, which drops the backslashes in Windows paths. Windows has no
POSIX quoting, so split with `posix=False` there instead.
"""

import os
import shlex

if os.name == "nt":
    _posix_split = shlex.split

    def _windows_split(command: str) -> list[str]:
        return _posix_split(command, posix=False)

    shlex.split = _windows_split
