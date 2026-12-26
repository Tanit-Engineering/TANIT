import os
import tempfile
import unittest

import release_files as rf
import version


class Versions(unittest.TestCase):
    def test_cargo_maps_to_tag_and_back(self):
        for cargo, tag in (("1.0.0-alpha", "vAlpha1.0"), ("1.5.0-alpha", "vAlpha1.5"), ("1.0.1-bravo", "vBravo1.0.1")):
            self.assertEqual(version.tag_from_cargo(cargo), tag)
            self.assertEqual(version.resolve(tag)["cargo_version"], cargo)

    def test_only_the_first_milestone_is_stable(self):
        self.assertEqual(version.resolve("vAlpha1.0")["stable"], "true")
        self.assertEqual(version.resolve("vAlpha2.0")["stable"], "false")


class Files(unittest.TestCase):
    def test_count(self):
        names = rf.expected("Alpha1.0", "1.1.0")
        self.assertEqual(len(names), 59)  # plus SHA256SUMS.txt = 60
        self.assertEqual(len(set(names)), 59)

    def build(self, skip=()):
        src, dst = tempfile.mkdtemp(), tempfile.mkdtemp()
        cargo = "1.0.0-alpha"
        raws = [f"tanit-{cargo}-{r}" for r, _ in rf.table()] + [f"tanit-cli-{cargo}-{r}" for r in rf.CLI]
        raws += [f"tanit-web-{cargo}.zip", "TANIT-1.1.0-py3-none-any.whl", f"tanit-{cargo}-windows-x64-setup.exe"]
        for raw in raws:
            if raw not in skip:
                with open(os.path.join(src, raw), "wb") as f:
                    if raw.endswith(".zsync"):
                        app = raw[:-6].encode()
                        f.write(b"Filename: " + app + b"\nURL: " + app + b"\n\n\x00sums")
                    else:
                        f.write(raw.encode())
        return rf.assemble("vAlpha1.0", "1.1.0", cargo, src, dst), dst

    def test_assemble_renames_aliases_and_sums(self):
        rc, dst = self.build()
        self.assertEqual(rc, 0)
        self.assertEqual(sorted(os.listdir(dst)), sorted(rf.expected("Alpha1.0", "1.1.0") + [rf.SUMS]))
        with open(os.path.join(dst, "TANIT-Alpha1.0-linux-x86_64.AppImage.zsync"), "rb") as f:
            self.assertIn(b"URL: TANIT-Alpha1.0-linux-x86_64.AppImage\n", f.read())

    def test_a_missing_file_fails_the_release(self):
        rc, dst = self.build(skip={"tanit-1.0.0-alpha-linux-aarch64.snap"})
        self.assertEqual(rc, 1)
        self.assertNotIn(rf.SUMS, os.listdir(dst))

    def test_missing_optional_file_passes_release(self):
        rc, dst = self.build(skip={"tanit-1.0.0-alpha-windows-x64.pdb.zip"})
        self.assertEqual(rc, 0)
        self.assertIn(rf.SUMS, os.listdir(dst))


if __name__ == "__main__":
    unittest.main()
