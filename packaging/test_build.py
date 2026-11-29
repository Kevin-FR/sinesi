import hashlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import build


def write_pe(path, content, machine=0x8664, subsystem=3):
    dos_header = bytearray(64)
    dos_header[:2] = b"MZ"
    dos_header[60:64] = len(dos_header).to_bytes(4, "little")
    pe_header = bytearray(94)
    pe_header[:4] = b"PE\0\0"
    pe_header[4:6] = machine.to_bytes(2, "little")
    pe_header[24:26] = b"\x0b\x02"
    pe_header[92:94] = subsystem.to_bytes(2, "little")
    path.write_bytes(dos_header + pe_header + content)


class WindowsPortableTests(unittest.TestCase):
    def test_portable_command_packages_the_desktop_and_cli_for_direct_launch(self):
        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            desktop, cli = directory / "sns-desktop.exe", directory / "sinesi.exe"
            write_pe(desktop, b"desktop", subsystem=2)
            write_pe(cli, b"cli")
            output = directory / "packages"
            argv = ["build.py", "--windows-portable", "--bin-dir", scratch, "--output", str(output)]
            with patch.object(sys, "argv", argv), patch.object(build.platform, "system", return_value="Darwin"):
                build.main()

            package, = output.iterdir()
            self.assertTrue(package.name.endswith("-windows-x64-portable.zip"))
            with ZipFile(package) as archive:
                self.assertCountEqual(archive.namelist(), [
                    "Sinesi.exe", "sinesi-cli.exe", "portable.txt", "SHA256SUMS",
                    "LICENSE", "Noto-OFL.txt", "network-asset-provenance.json",
                ])
                self.assertEqual(archive.read("Sinesi.exe"), desktop.read_bytes())
                self.assertEqual(archive.read("sinesi-cli.exe"), cli.read_bytes())
                expected = [f"{hashlib.sha256(archive.read(name)).hexdigest()}  {name}"
                            for name in archive.namelist() if name != "SHA256SUMS"]
                self.assertCountEqual(archive.read("SHA256SUMS").decode().splitlines(), expected)

    def test_arm64_executable_is_rejected_before_the_archive_is_created(self):
        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            write_pe(directory / "sns-desktop.exe", b"desktop", machine=0xAA64)
            write_pe(directory / "sinesi.exe", b"cli")
            destination = directory / "portable.zip"
            with self.assertRaisesRegex(SystemExit, "Expected a Windows x64 PE32\\+ binary"):
                build.windows_portable(directory, directory, destination, "0.1.0", "x64")
            self.assertFalse(destination.exists())

    def test_console_desktop_is_rejected_before_the_archive_is_created(self):
        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            write_pe(directory / "sns-desktop.exe", b"desktop")
            write_pe(directory / "sinesi.exe", b"cli")
            destination = directory / "portable.zip"
            with self.assertRaisesRegex(SystemExit, "Expected a Windows GUI binary"):
                build.windows_portable(directory, directory, destination, "0.1.0", "x64")
            self.assertFalse(destination.exists())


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
