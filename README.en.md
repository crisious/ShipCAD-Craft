# ShipCAD.ai

[한국어](README.md) · **English** · [中文](README.zh-CN.md) · [日本語](README.ja.md)

**ShipCAD.ai is an AI-assisted ship design tool covering conceptual design through structural, outfitting, and electrical review in a single workspace.** It provides a Korean interface and runs as both a desktop app and a web browser application.

Specify a ship type and target displacement to generate candidate designs and compare hull forms in 3D and lines plans. From the selected design, lay out compartments and hull blocks, review piping and electrical circuits, and aggregate materials. You can also import multiple RVM/REV files from existing facilities and compare them in a shared coordinate system.

[Get Started on Desktop](#quick-start) · [Web Execution and Server Deployment](WEB.md) · [Importing RVM Models](#importing-rvm-models)

> **Scope of Use**
> All calculation results in ShipCAD.ai are approximate estimates intended for preliminary and conceptual design. Do not use them for actual shipbuilding, loading, operational decisions, or classification society approval.

## Key Features

- **1. Initial Design (Hull Model · 3-View Lines Plan · Compartments · Hydrostatics/Resistance · Intact/Damage Stability · Loading)**: 3D hull views (isometric, profile, plan, body), 3-view lines plan (sheer, half-breadth, body), 6 ship-type presets, ITTC-1957 resistance and propulsion (RT/PE/PB) estimation, 6 IMO IS Code (A.749) criteria checks, SOLAS damage stability (flooded compartments and A/R index), and comparison with actual vessel reference data (Golden Ray)
- **2. Hull & Assembly (3D Block Structure · Assembly Block Plan · Plate Nesting · Strength)**: 3D block structure for shell plating, decks, frames, and pillars; estimated steel weight per block and erection schedule (Gantt); 12×3 m steel plate 2D nesting (utilization, scrap, cutting time); local and hull-girder longitudinal strength checks
- **3. Outfitting & Drawings (3D Outfitting · Plan · Schematic · A3 2D Drawing · MTO · Piping Catalog)**: Piping specification and nominal diameter catalog, Y-axis-priority routing, cable tray fill ratio (warning above 60%), A3 2D drawing sheets (with title block and MTO), and copyable bills of materials
- **4. Systems & Electrical (Single-Line Diagram · Instrumentation Loops · Cable Schedule · P&ID · Engineering Sheets)**: 440V 3-phase 60Hz rated current, cable sizing, voltage drop, and circuit breaker auto-calculation; 3-zone instrumentation loops (FIELD/JB/DCS); P&ID schematics and copyable engineering datasheets
- **5. Integration & ERM · AI Full Design · Empirical Ship DB**: One-click **AI End-to-End Automated Design** and OpenAI API integration, cross-discipline review, version history save/restore, whole-ship ERM/MTO procurement aggregation, 5-stage workflow canvas, and verification/import/custom JSON loading for 7 public empirical benchmark vessels (KCS, KVLCC2, JBC, DTC, S175, DTMB 5415, Golden Ray)

## Quick Start

Requires the latest stable Rust and Cargo supporting Rust Edition 2024, plus a graphical desktop environment. On macOS, the app loads the system Apple SD Gothic Neo font; Korean text rendering may be limited on other operating systems.

```sh
git clone https://github.com/crisious/ShipCAD-Craft.git
cd ShipCAD-Craft
cargo run --locked
```

> Supports the CLI screenshot option `cargo run --locked -- --screenshot output.png`.

### Importing RVM Models

Select files via **Import RVM** at the top or `⌘I` / `Ctrl+I`, or drag and drop files onto the window. You can also enter a path or open the piping module example under **Outfitting & Drawings → RVM Model** on the left. Multiple files can be chosen at once in the file picker, or passed on startup as `--rvm <file1> --rvm <file2>`.

- Use **Add RVM** or **+ Add File** to open additional files in the current scene. Each file uses its original coordinates; parts occupying the same position may overlap. Compare files that share a common origin and units.
- Uncheck an entry in the **Reference Files** list to hide it. Click a filename to highlight its geometry, or double-click to isolate that file. Click **Show All** to display all checked files together again. Click `×` on any file to close only that file.
- Overall model dimensions and geometry counts include visible files only. Adding or hiding files reframes the viewport to fit visible geometry while preserving your current viewing direction. If an error occurs while loading a file, previously opened files remain intact.
- Search by name in **Model Explorer** or click a part in the viewport to highlight its group in yellow. Double-click a group in the list to isolate that group and its child parts, and return with **Show All**.
- Drag to orbit, right-drag to pan, scroll to zoom, and double-click to fit all. Supports isometric, profile, plan, body, and wireframe views.
- Switches to fast view during orbit, pan, and zoom, and restores high-detail rendering once interaction stops. The time shown in the upper right measures rendering time for the last frame only, excluding framebuffer presentation and monitor scanout. Off-screen parts are culled without affecting the selected group or model bounds.
- `X`, `Y`, and `Z` in the bottom bar indicate the axis-aligned bounding dimensions of visible geometry. Curved surfaces are approximated as polygons. **Use as Hull Dimensions** is enabled only within valid dimension bounds; confirm that length, breadth, and depth align with the expected axes before applying. If superstructure is included, overall height may differ from hull depth.
- Imported reference geometry persists only during the current session. Saved designs retain only dimensions explicitly applied by the user. Original shell plating or piping is not converted into editable hull lines or piping systems.
- Supports 11 primitive types in binary RVM and text REV formats (up to 256 MB per file; split complex models by zone). Fallback material colors are used if no color table is present; transparency and separate attribute files are not applied. Verified against custom test datasets; behavior may vary depending on exporter versions.
- Public references consulted for format verification: [Binary Record Structure](https://github.com/cdyk/rvmparser/blob/master/src/ParserRVM.cpp) and [Coordinate Transformations](https://github.com/cdyk/rvmparser/blob/master/src/LinAlgOps.h).

### Default Ship-Type Presets

| Ship Type | Category | Default Dimensions (L × B × D, T) | Target Displacement |
| --- | --- | --- | --- |
| General Cargo Ship | General Cargo | 156.0 × 26.0 × 15.0 m, T 10.0 m | 30,000 t |
| Container Ship | Container | 260.0 × 32.2 × 21.5 m, T 12.5 m | 68,000 t |
| Tanker | Tanker | 245.0 × 42.0 × 21.0 m, T 14.8 m | 120,000 t |
| RO-RO Vessel | RO-RO / PCC | 195.0 × 32.2 × 28.0 m, T 9.2 m | 40,000 t |
| Bulk Carrier | Bulk Carrier | 225.0 × 32.2 × 19.8 m, T 13.6 m | 78,000 t |
| Offshore Support Vessel | OSV | 86.0 × 18.5 × 8.2 m, T 6.2 m | 6,800 t |

### Public Empirical & Benchmark Vessel Data (7 Built-In)

Load international standard benchmark vessel particulars into a 3D design from **Empirical Ships / EMPIRICAL** in the left sidebar or **Data Management → Empirical Ship DB**, and compare ShipCAD.ai estimates against published empirical values one-by-one or in batch.

| Code | Vessel / Type | Source | Principal Particulars (Lpp × B × D, T) | Published Displacement / Cb |
| --- | --- | --- | --- | --- |
| `KCS` | KRISO 3,600 TEU Container Ship | KRISO · SIMMAN · Tokyo 2015 | 230.0 × 32.2 × 19.0 m, T 10.8 m | 53,331 t / 0.6505 |
| `KVLCC2` | KRISO 300k DWT VLCC Tanker | KRISO · SIMMAN | 320.0 × 58.0 × 30.0 m, T 20.8 m | 320,438 t / 0.8098 |
| `JBC` | Japan Bulk Carrier Capesize Bulk Carrier | NMRI · YNU · SRC · Tokyo 2015 | 280.0 × 45.0 × 25.0 m, T 16.5 m | 182,829 t / 0.8580 |
| `DTC` | Duisburg Test Case 14,000 TEU Container Ship | ISMT (Univ. Duisburg-Essen) · SHOPERA | 355.0 × 51.0 × 30.15 m, T 14.5 m | 177,804 t / 0.6610 |
| `S175` | ITTC Standard Seakeeping & Stability Container Ship | ITTC | 175.0 × 25.4 × 15.4 m, T 9.5 m | 24,742 t / 0.5720 |
| `DTMB 5415` | U.S. Navy Surface Combatant Benchmark Hull | NSWC Carderock · SIMMAN · ITTC | 142.0 × 19.06 × 12.7 m, T 6.15 m | 8,635 t / 0.5070 |
| `Golden Ray` | M/V Golden Ray Pure Car Carrier (PCC) | NTSB MAR-21/03 · USCG | 188.7 × 35.4 × 36.25 m, T 9.4 m | 34,609 t / 0.5380 |

Add custom empirical data via JSON import at the bottom of **Empirical Ship DB** or **Register Current Design as Empirical Data**; entries are saved to `empirical_ships.custom.json`.

### Comparing Your First Design Candidates

ShipCAD.ai's core design, analysis, and AI end-to-end automated design workflows work immediately without an API key.

1. Inspect the default hull in **Hull Model**, or select a ship type from **Ship-Type Presets** on the left. Drag to rotate the hull and scroll to zoom.
2. In **AI Full Design** at the top, set a target displacement (for example, 30,000 t) and run **Compute Candidates** or **AI End-to-End Automated Design**. This executes hull candidate search, automatic outfitting layout, 440V busbar load balancing, integrated review, and version logging in one step.
3. Compare each candidate's displacement and error against the target, then click **Apply Design**. Check results under **Hydrostatics (incl. Resistance/Propulsion)** and **Stability (IMO IS Code & Damage Stability)**, and toggle **Previous Design** to compare dimensions and layouts before and after applying.
4. Click **Save** to write the current design to disk. Restore saved snapshots from **Data Management → Version History** or copy the **ERM Material Table**.

## Workspace Views

| Stage / View | Capabilities |
| --- | --- |
| **1. Initial Design** · Hull Model · Lines Plan | Edit principal dimensions and ship-type presets; inspect the 3D hull (isometric, profile, plan, body) and 3-view lines plan (sheer, half-breadth, body). |
| **1. Initial Design** · Compartments · Loading Plan | Inspect gross compartment volumes and compute cargo weights from cargo density and fill ratio. |
| **1. Initial Design** · Hydrostatics · Stability | Review draft-based hydrostatic tables/curves, ITTC-1957 resistance/propulsion estimates, 6 IMO IS Code (A.749) criteria, SOLAS damage stability, and real-ship reference data (Golden Ray). |
| **2. Hull & Assembly** · Hull Structure | Review 3D block structures (decks, frames, shell plating, pillars), block breakdown, estimated weights, erection schedule (Gantt), 12×3 m plate 2D nesting, and local/hull-girder longitudinal strength. |
| **3. Outfitting & Drawings** · Outfitting Design | Inspect equipment clearances, piping specs/weights, and tray fill ratios across 6 views: 3D outfitting, plan layout, schematic, A3 2D drawings, MTO, and piping catalog. |
| **4. Systems & Electrical** · Electrical Systems | Review 440V 3-phase 60Hz single-line diagrams (rated current, cable sizing, voltage drop, breakers), 3-zone instrumentation loops, cable schedules, P&IDs, and engineering datasheets. |
| **5. Integration & ERM** · AI Full Design · Data Management · Workflow | Run AI end-to-end automated design and OpenAI proposals, integrated review, whole-ship ERM material/procurement aggregation, version history restore, and the 5-stage workflow canvas. |

### Interpreting Calculation Results

- **Displacement** is calculated as submerged hull volume multiplied by seawater density (`1.025 t/m³`).
- **Loading Plan** uses gross compartment volumes before subtracting internal structural volume. Changing cargo loads does not automatically update draft or stability.
- **Stability** assumes a watertight hull, centerline center of gravity, and fixed trim, with a default illustrative `KG` of `8 m`. Damage stability (A/R index) and resistance/propulsion (ITTC-1957) are likewise preliminary approximation models.
- **Hull Structure, Nesting, Outfitting, Electrical, and ERM** values—such as block weights, plate utilization, piping weights, cable sizing, and voltage drops—use early-stage conceptual approximation formulas.

## Connecting OpenAI (Optional)

Direct connection requires internet access and `curl`. Set the `OPENAI_API_KEY` environment variable before launch, or enter a session key under **AI Full Design → Direct OpenAI Connection**.

For example, enter `Car carrier, 4 decks, 3 m frame spacing` and click **Request AI Design**. Review the proposed dimensions and displacement, then select **Apply AI Proposal**.

Requests send your design prompt, current dimensions, and target displacement to OpenAI. Outfitting and electrical features may also transmit relevant task context such as zone dimensions or circuit lists. Review outgoing data first, as API usage charges may apply. Never commit API keys to the repository.

## Design Files and Backups

**Save** and **Open** read and write files in the directory containing the executable. Under default Cargo settings, this is `target/debug/` for `cargo run --locked` and `target/release/` for `cargo run --release --locked`.

| File | Contents |
| --- | --- |
| `design.csv` | Hull dimensions, compartment count, deck/frame spacing, density, and compartment fill ratios |
| `design.fit.json` | Outfitting equipment and piping configuration |
| `design.power.json` | Electrical circuit data |
| `versions.json` | Design version history |
| `empirical_ships.custom.json` | User-added or imported empirical vessel data (optional) |

**Back up these four files before cleaning your build directory.** The default `target/` directory is ignored by Git, and running `cargo clean` deletes any design files stored inside it.

## Project Structure and Tests

**ShipCAD.ai** is built with Rust and `eframe`/`egui`.

| Path | Role |
| --- | --- |
| `src/main.rs` | App entry point, ship-type presets, 3D hull & 3-view lines plan, hydrostatics/resistance & propulsion, IMO/SOLAS stability & real-ship comparison, assembly block plan & plate nesting, AI end-to-end design |
| `src/workspace.rs` | 5-stage desktop workspace UI, top toolbar/navigation/bottom metric bar, node-based workflow canvas |
| `src/rvm/`, `assets/module.rev` | RVM/REV reference model parsing, navigation, rendering, and piping module example |
| `src/web/`, `src/offscreen.rs`, `web/` | Web server, offscreen rendering, browser input, and file upload |
| `src/beam.rs` | Structural member strength and hull-girder longitudinal strength calculations |
| `src/outfit.rs` | Automatic outfitting placement, piping catalog & routing, tray fill ratio, A3 2D drawing sheets, and MTO |
| `src/electric.rs` | 440V 3-phase 60Hz single-line diagram & busbar load balancing, 3-zone instrumentation loops, cable schedule, P&ID, and engineering datasheets |
| `src/review.rs` | Integrated hull/outfitting/electrical review and revision checks |
| `src/manager.rs`, `src/manager/trials.rs` | Design version history, whole-ship ERM material/procurement aggregation, and integrated trials |
| `src/empirical.rs`, `assets/empirical_ships.json` | Public empirical & benchmark vessel DB (7 ships), displacement fitting & error verification, and custom JSON import/save |
| `assets/` | Viewport background assets (`paper.png`, `ocean.png`) and generation script (`comfy_canvas.py`) |

```sh
cargo check --locked
cargo test --locked
```
