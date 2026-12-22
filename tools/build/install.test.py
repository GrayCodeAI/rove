#!/usr/bin/env python3
"""Run with python3 tools/build/install.test.py; needs neither Cargo nor a network."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[2] / "install.sh"


@unittest.skipUnless(sys.platform.startswith("linux"), "Linux keeps Rove in a folder, not a bundle")
class UninstallTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()

    def program(self, name, text="#!/bin/sh\nexit 0\n"):
        path = self.home / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)
        return path

    def install(self, folder):
        """What an install, and the updates after it, leave in `folder`."""
        self.program(f"{folder}/rove")
        self.program(f"{folder}/LICENSE", "MIT License\n")
        self.program(f"{folder}/THIRD-PARTY-NOTICES.txt", "ROVE THIRD-PARTY NOTICES\n")
        self.program(f"{folder}/.rove.old-1790000000")
        self.program(f"{folder}/.rove-install.a1B2c3/verify/manifest")
        self.program(f"{folder}/.rove-update-4242/root/rove/rove")
        return self.home / folder

    def uninstall(self, **env):
        env = {"PATH": os.environ["PATH"], "HOME": str(self.home), **env}
        return subprocess.run(
            ["sh", str(SCRIPT), "--uninstall"], env=env, check=True, capture_output=True, text=True
        ).stdout

    def test_other_programs_in_the_install_folder_stay(self):
        folder = self.install(".local/bin")
        mine = self.program(".local/bin/mine")
        self.uninstall(ROVE_INSTALL_DIR=str(folder))
        self.assertEqual(list(folder.iterdir()), [mine])

    def test_a_folder_of_its_own_goes_with_its_link(self):
        folder = self.install(".local/share/rove/build")
        data = self.program(".local/share/rove/session")
        link = self.home / ".local/bin/rove"
        link.parent.mkdir(parents=True)
        link.symlink_to(folder / "rove")
        self.uninstall()
        self.assertFalse(folder.exists())
        self.assertFalse(link.is_symlink())
        self.assertTrue(data.exists())

    def test_the_link_to_an_install_elsewhere_is_no_install(self):
        folder = self.install(".local/share/rove/build")
        mine = self.program(".local/bin/mine")
        link = mine.with_name("rove")
        link.symlink_to(folder / "rove")
        said = self.uninstall(ROVE_INSTALL_DIR=str(link.parent))
        self.assertIn("No Rove install found", said)
        self.assertEqual(sorted(link.parent.iterdir()), [mine, link])
        self.assertTrue((folder / "rove").exists())


if __name__ == "__main__":
    unittest.main()
