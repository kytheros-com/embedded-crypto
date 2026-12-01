"""Verify the NIST archive and emit the selected AES-256-GCM records."""

import hashlib
import sys
from pathlib import Path
from zipfile import ZipFile

DIGEST = "f9fc479e134cde2980b3bb7cddbcb567b2cd96fd753835243ed067699f26a023"

archive = Path(sys.argv[1])
if hashlib.sha256(archive.read_bytes()).hexdigest() != DIGEST:
    raise ValueError("NIST GCM archive SHA-256 mismatch")

print("# file PTlen(bits) AADlen(bits) Count Key IV AAD PT CT Tag")
with ZipFile(archive) as source:
    for name in ("gcmEncryptExtIV256.rsp", "gcmDecrypt256.rsp"):
        headers = {}
        seen = set()
        for group in source.read(name).decode().replace("\r\n", "\n").split("\n\n"):
            if group.startswith("["):
                headers = dict(line[1:-1].split(" = ") for line in group.splitlines())
                seen.clear()
            if not group.startswith("Count") or (
                headers.get("Keylen"), headers.get("IVlen"), headers.get("Taglen")
            ) != ("256", "96", "128"):
                continue
            fields = dict(line.split(" = ", 1) for line in group.splitlines()
                          if " = " in line)
            status = "PT" in fields
            if status in seen:
                continue
            seen.add(status)
            values = [fields.get(field, "FAIL") or "-" for field in
                      ("Key", "IV", "AAD", "PT", "CT", "Tag")]
            print(name, headers["PTlen"], headers["AADlen"], fields["Count"], *values)
