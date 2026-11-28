import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import build


class WindowsPortableKitTests(unittest.TestCase):
    def test_manifest_hashes_the_archived_project_when_the_source_is_replaced(self):
        member = "Echo-de-la-classe.sinesi"

        class ReplaceProjectAfterCopy(ZipFile):
            def write(self, filename, arcname=None, *args, **kwargs):
                super().write(filename, arcname, *args, **kwargs)
                if arcname == member:
                    replacement = filename.with_suffix(".new")
                    replacement.write_bytes(b"new project")
                    replacement.replace(filename)

        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            project = directory / "extension.sinesi"
            project.write_bytes(b"original project")
            destination = directory / "kit.zip"
            with patch.object(build, "ZipFile", ReplaceProjectAfterCopy), patch.object(
                build, "windows_x64_binaries", return_value=[]
            ):
                build.windows_portable_kit(directory, destination, project)

            self.assertEqual(project.read_bytes(), b"new project")
            with ZipFile(destination) as archive:
                self.assertEqual(archive.read(member), b"original project")
                expected = hashlib.sha256(b"original project").hexdigest()
                checksums = archive.read("SHA256SUMS").decode().splitlines()
                self.assertIn(f"{expected}  {member}", checksums)


if __name__ == "__main__":
    unittest.main()
