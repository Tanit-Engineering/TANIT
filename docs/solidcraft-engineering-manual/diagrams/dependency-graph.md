# Crate Dependency Architecture Graph

```mermaid
graph TD
    apps_solidcraft["apps/solidcraft"] --> solidcraft_ui_egui["crates/ui-egui"]
    apps_solidcraft --> solidcraft_engine["crates/engine"]

    solidcraft_ui_egui --> solidcraft_viewport_egui["crates/viewport-egui"]
    solidcraft_ui_egui --> solidcraft_ui_kit["crates/ui-kit"]
    solidcraft_ui_egui --> solidcraft_panel_layout["crates/panel-layout"]
    solidcraft_ui_egui --> solidcraft_engine["crates/engine"]

    solidcraft_viewport_egui --> solidcraft_viewport_gpu["crates/viewport-gpu"]
    solidcraft_viewport_gpu --> solidcraft_viewport["crates/viewport"]
    solidcraft_viewport_gpu --> solidcraft_render["crates/render"]
    solidcraft_viewport_gpu --> wgpu["wgpu 30"]

    solidcraft_engine --> solidcraft_doc["crates/doc"]
    solidcraft_engine --> solidcraft_format["crates/format"]
    solidcraft_engine --> solidcraft_io["crates/io"]

    solidcraft_doc --> solidcraft_sketch["crates/sketch"]
    solidcraft_doc --> solidcraft_kernel["crates/kernel"]
    solidcraft_doc --> solidcraft_feature_sheet_metal["crates/feature-sheet-metal"]
    solidcraft_doc --> solidcraft_feature_holes["crates/feature-holes"]
    solidcraft_doc --> solidcraft_feature_weld["crates/feature-weld"]

    solidcraft_sketch --> cad_values["solidcore/crates/cad-values"]
    solidcraft_sketch --> spade["spade (Delaunay)"]

    solidcraft_kernel --> solidcraft_kernel_api["crates/kernel-api"]
    solidcraft_kernel --> solidcraft_kernel_solidcore["crates/kernel-solidcore"]

    solidcraft_kernel_solidcore --> solidcore_ops["solidcore/crates/solidcore-ops"]
    solidcore_ops --> solidcore_record["solidcore/crates/solidcore-record"]
    solidcore_ops --> solidcore_tess["solidcore/crates/solidcore-tess"]
```
