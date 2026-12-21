# marigold

`marigold` aims to be a general-purpose scene renderer and light transport simulator. It is written in Rust and uses `vulkano` for Vulkan.

## feature highlights

Here's a list of interesting features, or notable problems I had to solve in the making of `marigold`.

- 

## progress & earlier iterations

The current version of `marigold` is very early in development. In past iterations, `wgpu` was used instead of Vulkan, and there have been two rewrites and a rename. Making a standalone renderer is a big task, so I learned many things along the way that required me to restart a few times.

Most notably, I realized that `wgpu` was not suitable for this project. I already knew I was strictly supporting Vulkan, so not being able to use all of its features felt limiting. I wanted to branch out into supporting hardware accelerated ray tracing, which wgpu supports, but its implementation is not yet very mature. Part of the switch was also for learning purposes; I've been meaning to learn Vulkan for a very long time and this seemed like a very good excuse to.

Regardless, until the current iteration of `marigold` is up to speed, you may want to check out the older versions of it, which are more fully-featured:
- [the 3rd iteration](https://github.com/ambrosia13/marigold/tree/old_wgpu) (the most recent)
  - support for a two-level acceleration structure (TLAS and BLAS) for more flexible instancing
  - a very optimized CPU-built binary BVH implementation with high configurability
    - supports binned SAH, median splits if forcing a split is necessary, and "adaptive sweep" which is my way of finding a cheap decent quality split
  - a polymorphic BVH traverser in Slang using generics
    - allows the same ray tracing code to be used for the TLAS and the BLAS and (in theory) any geometric primitive, as well as for both closest-hit and any-hit rays
  - a floating-window-style UI using `egui` to configure the app
- [the 2nd iteration](https://github.com/ambrosia13/goldenrod_renderer)
  - the first project that uses Slang for a more advanced and more maintainable shader codebase
  - uses spectral rendering for more accurate lighting
  - uses a measured camera response curve to tonemap to mimic the look of real film & digital photos
  - a side-panel-style UI (similar to game engine editors) using `egui` to configure the app with a dynamic resizing "game window" viewport
- [the 1st iteration](https://github.com/ambrosia13/goldenrod/tree/main)
  - the initial binary BVH implementation to accelerate triangle intersections
  - shader codebase fully written in wgsl
  - support for HDR cubemaps to act as the sky
  - spectral rendering 
  - advanced path tracing features such as dispersion (wavelength-dependent IOR)

# Vulkan validation

The Vulkan validation layer is recommended when developing this project, as it helps greatly with debugging. However, it is not enabled in-app; use something like `vkconfig gui` to force the layer on regardless of the app code. This is more convenient, simplifies the code, and allows customizing validation settings according to use case.

# Workspace structure

This project is split into multiple crates in a workspace. The main workspace, `marigold`, contains the main app executable code. All assets and shaders are placed within the `marigold` workspace member, for simpler asset finding code.

Self-contained subsystems are split into their own workspace members, such as `bvh`. This is useful for certain math/logic-heavy crates which benefit from release mode optimizations; this way, the most performance-critical parts of `marigold` can be built in release mode without slowing down the entire build process.

A list of all the workspaces and their purpose:
- `marigold`: main app
- shader_compilation: code for compiling all shaders, in its own crate so that it can be used in `build.rs` and during runtime
- bvh: the bounding volume hierarchy implementation, meant to be compiled in release mode for much faster builds
- mesh_interface: shared interface for meshes in `marigold`, needed to support multiple mesh-loading binary crates
- gltf_loading: shared library for loading gltf scenes into meshes as defined by the mesh interface

# Profiling and testing

## In marigold

Profiling in `marigold` is still a work-in-progress. For now, detailed statistics for the CPU-side construction of bounding volume hierarchies is logged and/or written to disk.

To use this functionality in `marigold`, use the environment variable `PROFILING_INFO`:
- If set to 0 or unset, no data will be collected.
- If set to 1, data will be logged to stdout.
- If set to 2, data will be logged and written to disk at the asset root directory in `bvh_debug`.

Note that collecting profiling information incurs a little extra cost for measuring all the statistics. If `PROFILING_INFO` is set to 0 or unset, this expensive information is not collected, minimal logging is done, and nothing is written to disk. 


For example, to log BVH statistics and save them to disk when running a dev build, use this command:
```
PROFILING_INFO=2 cargo run -p marigold
```

# Building with cargo

To build and run the main executable, use `cargo run -p marigold`.

The slang shader language compiler, `slangc`, is required. You must either set it as the environment variable `SLANGC` or add it to your shell `PATH`. The latter should already be true if you've installed Slang using any traditional means, like an installer or a package manager.

Shader source code is placed in `assets/shaders/slang`, and any shader file with a valid entrypoint is automatically compiled to the target shader language (SPIR-V), and placed in `assets/shaders/target` at the same relative path and with the extension removed. Compilation happens at build time, and the build will fail if there are any compile errors.

Shader compile errors may be too long to be printed to stdout, so they are placed in `shader_compile_errors/latest.log`. Previous instances of this file are renamed to reflect their timestamp.

# Building with make

This is useful for preparing a binary for programs like RenderDoc and NVIDIA NSight, or for bundling the program into a distributable archive. After the build, the binary `target/<profile>/marigold` is copied to `out/marigold/marigold`.

- `make debug`: builds the program in debug mode
- `make release`: builds the program in release mode
- `make nsight`: builds the program in debug mode, providing configuration required for nsight debugging
  - enables shader debug info
- `make bundle`: performs `make release`, then archives `out/marigold` into `out/marigold.tar.gz`.
- `make clean`: delete the entire `out` directory
- `make scrub`: deletes non-build related directories that may have accumulated debug info over time
  - `marigold/bvh_debug` and `marigold/shader_compile_errors`

# Environment variables

## when building

- `SLANGC`: path to `slangc` executable, if not present, assumed to be in the shell `PATH`
- `SHADER_DEBUG_INFO`: set to any value other than 0 to enable shader debug info as a flag passed to the slang compiler

## when running

- `WINIT_UNIX_BACKEND`: if set to `x11`, creates an X11 window; if set to `wayland`, creates a Wayland window; if unset, let the window library decide. This is useful for programs like RenderDoc which don't work well in Wayland. Has no effect outside of Linux.
- `PROFILING_INFO`: set to 1 to log and 2 to additionally write specific profiling information to disk.
- `ECS_SINGLE_THREADED`: set to any value other than 0 to make `bevy-ecs` use a single threaded system executor. This doesn't make the program as a whole run as a single thread, just the ECS backend. For program-wide single threading, use this environment variable in combination with `RAYON_NUM_THREADS=1`.
