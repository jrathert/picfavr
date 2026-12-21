# PicFavr roadmap

## 0.7.1 — Local use

The [product scope](mission.md) covers two Windows desktop tools: PicFavr
for independent reviews and PicFavr Collect for comparing and copying favorites.
Both use the same [ratings format](../docs/saving-strategy.md). Windows is
the locally tested platform. See the [developer guide](../docs/development.md)
for the local checks.

## Planned validation and distribution

- [ ] Run two simultaneous reviews under different names on separate computers
      with the same locally available OneDrive folder.
- [ ] Verify cache reuse after synchronization and refresh after changing a photo.
- [ ] Reopen each review and compare saved scores with the combined results.
- [ ] Review [English and German text](../src/language.rs) and check that
      labels fit in both windows.
- [ ] Test both programs on Windows, Linux and macOS. Check dialogs, shortcuts,
      responsiveness with large photos, orientation and HEIC decoding without
      a separately installed codec.
- [ ] Review [HEVC licensing](techstack.md) before distribution.
- [ ] Automate builds, test downloadable packages and publish supported OS
      versions and processor architectures.
