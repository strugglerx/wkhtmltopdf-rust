#!/usr/bin/env python3
"""Update Formula/wkrs.rb version and platform SHA256 checksums from SHA256SUMS.txt."""

import argparse
import pathlib
import re
import sys

PLATFORMS = ("macos-arm64", "macos-amd64", "linux-arm64", "linux-amd64")


def parse_sums(sums_text: str) -> dict[str, str]:
    sums: dict[str, str] = {}
    for raw_line in sums_text.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) < 2:
            continue
        digest, filename = parts[0].lower(), parts[-1].lstrip("*")
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"invalid SHA-256 digest in sums file: {digest!r}")
        sums[pathlib.Path(filename).name] = digest
    return sums


def update_formula(
    formula_text: str, tag: str, sums: dict[str, str], allow_missing: bool = False
) -> str:
    clean_tag = tag if tag.startswith("v") else f"v{tag}"
    version = clean_tag.lstrip("v")

    updated, count = re.subn(
        r'^(\s*version\s+)"[^"]+"',
        rf'\1"{version}"',
        formula_text,
        count=1,
        flags=re.MULTILINE,
    )
    if count != 1:
        raise ValueError("could not find `version \"...\"` line in formula")

    # Update header comment references if present
    updated = re.sub(r"v\d+\.\d+\.\d+(?:[-+][A-Za-z0-9.]+)?", clean_tag, updated)

    for platform in PLATFORMS:
        artifact = f"wkrs-{clean_tag}-{platform}.tar.gz"
        digest = sums.get(artifact)
        if not digest:
            if allow_missing:
                continue
            raise KeyError(f"missing checksum for {artifact} in SHA256SUMS.txt")

        pattern = re.compile(
            rf'([ \t]*url\s+"[^"]*-{re.escape(platform)}\.tar\.gz"\s*\n)([ \t]*#?[ \t]*sha256\s+"[^"]*"\s*\n)?'
        )

        def repl(match: re.Match[str]) -> str:
            url_line = match.group(1)
            indent_match = re.match(r"^([ \t]*)", url_line)
            indent = indent_match.group(1) if indent_match and indent_match.group(1) else "      "
            return f'{url_line}{indent}sha256 "{digest}"\n'

        updated, replaced = pattern.subn(repl, updated, count=1)
        if replaced != 1:
            raise ValueError(f"could not locate url block for platform {platform}")

    return updated


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True, help="Release tag (e.g. v0.6.1)")
    parser.add_argument("--sums", required=True, type=pathlib.Path, help="Path to SHA256SUMS.txt")
    parser.add_argument(
        "--formula",
        default=pathlib.Path("Formula/wkrs.rb"),
        type=pathlib.Path,
        help="Input Formula path",
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        help="Output Formula path (defaults to overwriting --formula)",
    )
    parser.add_argument(
        "--allow-missing",
        action="store_true",
        help="Skip platforms absent from SHA256SUMS.txt instead of failing",
    )
    args = parser.parse_args()

    sums = parse_sums(args.sums.read_text(encoding="utf-8"))
    formula_text = args.formula.read_text(encoding="utf-8")
    rendered = update_formula(
        formula_text, args.tag, sums, allow_missing=args.allow_missing
    )

    out_path = args.out or args.formula
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(rendered, encoding="utf-8")
    print(f"Updated {out_path} for {args.tag} ({len(PLATFORMS)} platform checksums)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
