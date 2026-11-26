# Third-Party ABI Notice — SLAM

NBA 2K14 UI Extensions implements clean-room Rust FFI bindings in `crates/win32-ffi/src/slam.rs`
compatible with **SLAM (Script Loader & Add-on Manager for NBA 2K14)** SDK v1:

- **Project:** https://github.com/Dokitooo/SLAM
- **License:** BSD-2-Clause License

No SLAM source code is vendored in this repository; only ABI-compatible struct layouts
(`SLAM_ModInfo`, `SLAM_API`, `SLAM_CoreInfo`) are declared for runtime interoperability.
