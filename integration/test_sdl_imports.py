"""Compare the import libraries against objdump's named-export tables."""

import argparse
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from build_windows import REQUIRED_SYMBOLS, import_library


def named_exports(output):
    # Classic GNU objdump puts names in a separate table. Newer releases
    # include them in the Export Address Table, under the Name column.
    classic = "[Ordinal/Name Pointer] Table"
    if classic in output:
        table = output.split(classic, 1)[1].strip().split("\n\n", 1)[0]
        return set(re.findall(r"^\s*\[\s*\d+\]\s+(\S+)\s*$", table, re.M))
    table = re.search(r"(?m)^\s*Export Address Table\s+--[^\n]*\n([^\n]+(?:\n[^\n]+)*)", output)
    if table:
        return set(re.findall(
            r"(?m)^\s*\[\s*\d+\]\s+\+base\[\s*\d+\]\s+[\da-fA-F]+\s+([A-Za-z_]\w*)\s*$",
            table[1],
        ))
    raise AssertionError("objdump did not show an export-name table")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mingw", type=Path)
    parser.add_argument("runtime", type=Path)
    args = parser.parse_args()
    fixture = """The Import Tables
    4320  12  1 GetProcAddress

[Ordinal/Name Pointer] Table
    [   0] SDL_AddTimer
    [   1] SDL_GetError

Other table
    [   0] unrelated
"""
    assert named_exports(fixture) == {"SDL_AddTimer", "SDL_GetError"}
    with TemporaryDirectory() as temporary:
        build = Path(temporary)
        for library in REQUIRED_SYMBOLS:
            dll = args.runtime / (library + ".dll")
            output = subprocess.check_output([args.mingw / "objdump.exe", "-p", dll], text=True)
            expected = named_exports(output)
            assert set(REQUIRED_SYMBOLS[library]) <= expected, dll
            import_library(args.mingw, args.runtime, build, library)
            definition = (build / f"{library}.def").read_text().splitlines()
            assert definition[0] == "EXPORTS" and set(definition[1:]) == expected, dll
            print(f"{dll.name}: verified {len(expected)} named exports")


if __name__ == "__main__":
    main()
