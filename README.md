<img align="right" src="icons/SpinVista.png" width="88" alt="SpinVista icon">

# SpinVista

**Compare and analyze zero- to ultralow-field NMR spectra on macOS and Windows.**

Open a folder of HDF5 acquisitions to see how peaks move across an experiment. Stack scans, measure the same frequency interval across the series, and export the results to CSV. SpinVista runs offline and leaves the original signals unchanged.

> **[MIT + NO CLAUDE (MITNC-1.0)](LICENSE)** · SpinVista is source-available. Section 2 excludes Anthropic and specifies how the terms apply to independent users.

[Build for macOS](#macos-on-apple-silicon) · [Build for Windows](#windows) · [Measure peak areas](#measurements-and-graphs) · [Try peak tracking](#try-peak-tracking-on-a-voltage-sweep)

![SpinVista Stacked tab showing eight color-coded spectra on a shared frequency axis from 0 to 5 Hz](docs/screenshots/stacked.png)

*Eight synthetic scans in Stack view. Follow the tallest peak near 2.2 Hz from the bottom trace to the top.*

## Compare the same scans in two more views

| Overlay | Intensity map |
| --- | --- |
| [![Eight superimposed spectra with a small shift in each peak](docs/screenshots/overlay.png)](docs/screenshots/overlay.png) | [![Eight rows with four red bands showing peak position and intensity](docs/screenshots/matrix.png)](docs/screenshots/matrix.png) |
| Place all scans on the same baseline to compare peak positions and heights. | Read each scan as a row. The slant of the red bands shows how the peaks shift. |

## Measure a peak across the series

Choose **Analyze > Integral** and drag across a peak once. SpinVista measures the area in every selected scan. In this example, the shaded 1–2 Hz interval stays fixed while the plot on the right shows the area decreasing across the eight scans.

![SpinVista applying a shared integration interval to eight spectra and plotting the resulting peak areas](docs/screenshots/integration.png)

Use **Joint fit** to fit several spectra with shared parameters, or **Track** to follow moving peaks. Export a graph as PNG for a presentation or save the numbers as CSV for further analysis.

## Workspace

The ribbon groups commands under **File**, **Home**, **View**, **Process** and **Analyze**. Choose **Home** for common commands. Switching tabs leaves the current measurement intact.

The **Stacked** tab appears when you mark multiple spectra, open a comparison or select a 2D series. Select several spectra and choose **Stack** or **Overlay**. In a comparison, use **Single** for the focused trace or **Map** for an intensity display. **Stacked** includes layout, trace adjustment, normalization, order and visibility controls.

Choose **Time**, **Magnitude** or **Real** on the ribbon. The right toolbar groups pointer, zoom, pan and crosshair tools above zoom out, fit view and three intensity controls. The bottom arrows move between pages, and the bottom sidebar button toggles **Spectra**. Drag a single spectrum to pan and double-click to fit the view. In a stack the pointer selects rows. Choose the hand to pan.

Use **Process** for signal preparation, windowing, phase, arithmetic and templates. Use **Analyze** for integration, SNR, peak tracking and fitting. The top right sidebar button hides the inspector without ending a measurement. Reopen it and choose **Analyze** in the inspector to resume. **Analyze > End** exits the tool.

Open **Detailed results and notes** in the inspector or toggle **View > Results** for a resizable table below the spectrum when results are available. A dash in the table indicates an unavailable value. Use **CSV** to export.

## Touch on macOS

On macOS 27 or later, the viewer accepts direct touch gestures supplied by macOS, including through a remote session that forwards native touch. Tap controls, drag with one finger to use the selected tool, or scroll with two fingers. Select Pan to move the spectrum. Pinch over a spectrum or time trace to zoom the horizontal axis around the gesture center. Vertical scrolling over the spectrum changes intensity.

## Independent spectra

On Windows extract the whole ZIP and start **SpinVista.exe**. Keep the zulf-engine directory next to it. On macOS use the native build instructions below. All imports read the original HDF5 signals without overwriting them.

1. Choose **File > Open**, **Folder** or drag files and folders into the viewer. Every supported top-level key gets its own numbered spectrum and thumbnail. The file is the acquisition container. Keys can differ between files. Each acquisition requires a positive sampling_rate and numeric one-dimensional signals. The importer skips exp_config.
   - Drop files onto the spectrum when the blue **Drop to stack** label appears. A single spectrum starts a comparison. Dropping onto an existing comparison extends it in stacked mode. Each spectrum appears at most once in that stack.
   - For a single-key target, each incoming file contributes the matching key when available. Other keys stay on individual pages. Files without a match contribute all their signals, as do files dropped on a mixed-key comparison.
   - Drop on the Spectra sidebar to open separate spectra. A 2D map stays a map until you convert it to a 1D stack.
2. **Spectra > By file** groups the channels of one acquisition. Click the filename to mark its spectra. **By key** groups sweeps across acquisitions. **Separate** gives a flat list of spectrum pages. Use + or − to expand or collapse groups.
3. Click one spectrum, Ctrl/Cmd-click to toggle additional pages or Shift-click for a range. **Select** offers all spectra, same key, each available key and named selections. Enter a name and save to reuse the current group. Named selections travel with the project.
4. Choose **Stack** or **Overlay** for marked pages. Single-spectrum pages stay available. A comparison is another view of the same spectra, so changes to a spectrum appear wherever it is used. **Series** builds one comparison per key with two or more spectra. **2D series** opens those comparisons as row maps. Use **Convert to spectra** before working on individual rows.
5. Choose the **Pointer** arrow or press **Esc**. Click anywhere within a stacked spectrum’s row, including the space above or below the line. A pale blue band shows the selected row. Ctrl/Cmd-click toggles another row. Shift-click adds a range. Click the left, right, top or bottom margin outside the stack to clear the highlights and process all visible spectra. This leaves earlier edits intact. Double-click a row to open **Stacked > Adjust**, then choose **Phase** or **Processing**. If the selection changes while you have pending processing edits, reselect the original group to keep the draft or load settings for the new selection. The separate analysis selector can override the analysis target.
6. **View > Display** changes the legend or active trace color. **File > Files** changes source order. Right-click the plot and choose **Invert Order** to reverse the display. Deleting a page removes a view from the document. No acquisition is deleted.
7. Save a .zulf.json project to keep settings, selection groups, layout, regions, guesses, plots, fitted values and tracked peak assignments. Files under the project directory are referenced relatively. Move the entire folder together. Old projects are migrated using the keys recorded in them. Reimport to discover other channels. Keep a backup when upgrading.
8. **Undo** and **Redo** cover document edits, including processing, page order, phase and manual assignments. History is session-only and limited to 16 revisions. Use Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z. Zoom has its own previous and next history with Shift+Left and Shift+Right.

## Measurements and graphs

- Choose **Analyze > Integral** or press **I**. Drag across a region or type limits. **Keep & add region** preserves the current interval. Draw the next one to compare both areas. Saved bounds remain editable. Signed and absolute integration, local baseline choices and cumulative curves retain the original script conventions. Areas are measured independently of display gain.
- For **SNR**, mark the signal and then a separate noise interval containing at least eight FFT bins. For an ordinary **Lorentzian fit**, draw an interval, click to add centers and drag a marker horizontally to reposition it. Select a single spectrum in the analysis panel to override its fit setup. Use **Use shared fit setup** to resume inheritance. Preview or run the fit to calculate curves. Changing the setup invalidates the live fit.
- Open **Plots** in the top bar and choose Integrals, SNR or Peaks. Mark the region on the spectrum. Alternatively use **New plot** from an existing result. **Add series** appends compatible results to the open or latest plot. A graph keeps the values at capture time. Remeasure after a processing change.
- Each graph has a name, editable X/Y values, series fits and CSV/PNG output. Click a data point to visit its source. Edits in the table affect the graph only. Choose **Pin to page** to display up to two graphs beneath the spectrum. Click a pinned graph to edit it. Stored fit and tracking graphs can reopen assignments when the original comparison and processing still match.
- Voltage suffixes such as _3.0V.h5 supply initial X values. Other acquisitions use file numbers. Edit the values under **Edit X axis**. Channels are grouped by key, independent of order.
- **File > PNG** captures the spectrum canvas, including pinned plots. **Plot PNG** captures the graph. Use **Export CSV** for measured quantities, per-spectrum phase, processing, regions and fit metadata.
- Click **Zoom** to drag horizontally. Press **Z** to cycle through vertical, box and horizontal zoom. **View > Range** accepts an intensity factor. **C** enables a drag between two points to measure separation and the intensity ratio. **Esc** returns to the Pointer without resetting the current view.

## Try peak tracking on a voltage sweep

1. Choose **File > Series**. Open your voltage sweep and select a channel. Under **Analyze > Track**, drag across the pair of peaks you want to follow. This switches to FFT magnitude. The default settings look for two tracks, with 20% minimum prominence, 40 mHz minimum separation and an 80 mHz limit on motion between traces. Select **Track peaks** again after changing the settings.
2. Select **Separation P1–P2** above the chart. A scan needs two resolved peaks to give a separation value. Tracking uses FFT-bin locations. For a fitted center and width, use the Lorentzian tools below.
3. Choose **Expand** for a larger chart. Click a point to select its spectrum. Use **Restore** to return to the traces. To correct a detection, open **Review assignments**, select a trace and peak, then click the correct position on the spectrum. Use × beside a peak to discard it. Manual picks snap to a frequency bin and leave width blank. You can also drag a tracking dot within the selected band. Save the graph before rerunning tracking.

Tracking follows the file order separately for each channel. It starts with the most complete and prominent set of peaks and matches nearby frequencies in both directions. Use **File > Files** to check the source order. Prominence is a percentage of the maximum magnitude inside the selected band for each trace. Review missing, ambiguous or crossing assignments. P1 and P2 here mean the first two tracked peaks. Their separation is absolute in mHz, the midpoint is in Hz and the height ratio is P2 divided by P1. A picked width is measured at half prominence.

## Live phase correction

Press **P** or choose **Process > Phase**. Drag the floating panel by its title. Use the P0 slider, enter an angle in degrees or use the ± buttons for 1° steps. For P1, choose a delay in ms or slope in degrees per Hz. Enter a pivot frequency in Hz or choose **Pick on plot** and click the spectrum. P0 is the phase at the pivot.

The applied angle in degrees at frequency f is P0 + 0.36 × delay_ms × (f − pivot_Hz). The display uses the real part of F × exp(i × angle) with the angle converted to radians. It updates continuously without a new FFT or changes to your zoom. Magnitude and time signals are unchanged. **Compare with 0°** bypasses both phase terms. **Reset** clears both and resets the pivot. Close with **P** or **×** to retain the current settings. The command-line flag --phase opens the panel on startup.

The correction applies to the processing targets shown in the panel. Drag vertically in the phase pad with the left button for P0 or right button for P1. Ctrl/Cmd slows the change. Use +180°, drag the pivot line or select the largest visible peak. Integral and SNR measurements refresh on release. Rerun a fit after changing phase.

## Signal preparation and templates

Open **Process > Prepare** to preview the focused target FID and FFT while adjusting settings. The preview shows the file and channel. Check the target count on the Apply button before processing. Each spectrum retains its settings. Closing the dialog discards the draft. The original HDF5 files stay unchanged.

- **Signal** controls calibration, initial cut, moving average, DC removal and zero filling. Zero filling increases sampling density on the frequency axis without increasing the acquisition time.
- **Process > Apodization** opens **Window & baseline** and offers exponential and Gaussian apodization with line broadening in mHz, plus a decaying half-Hann taper. Windowing follows signal preparation and changes fitted linewidths. The optional constant, linear or quadratic baseline is fitted to the complex FFT within the processing band before phase rotation. Select **Protect peak interval** to exclude a signal from the background fit. This setting is separate from the local baseline used by Integral. Window and frequency baseline start off.
- **File → Virtual** or **Spectra → By file → + Virtual key** defines a named spectrum for every compatible file in this project. For example, enter `Difference` and `X - Z`. Check the preview and compatible file count, then choose **Create virtual key**. Missing inputs or incompatible lengths are listed and skipped. Names must be unique.
  - **By file** shows the new **fx** key with the original keys. **By key** groups the same virtual key across files. Use **Select same key** and **Stack Items** to compare them. Each copy has independent processing settings. The virtual signal is calculated from raw keys with the default processing settings initially. It never writes a dataset into the HDF5 file.
  - **Add to future imports in this project** defaults to on. Reopen **Virtual keys** and toggle **Auto** for each definition to change this. Existing spectra stay in the document. Save the project to keep the rules and retain the original files.
  - Enter `X + Y`, `X - Y`, `X + 2Y`, `(X + Y) / 2` or `0.75*X - 0.25*Y + Z`. Names are case-sensitive. Quote unusual names, for example `"Sensor A" - "Sensor B"`. Use the key buttons to append names. Only linear expressions are supported. Multiply or divide by numbers and use parentheses to group terms.
  - Click **Rename** beside a project key, or right-click its entry in **By file** and choose **Rename virtual key**. This changes its name across the project and future imports. Its formula and individual processing settings stay the same.
- **Arithmetic** combines raw signals before processing. **Reference** adds gain × reference to each selected file. **Channels** uses A + gain × B within each file. Set gain to −1 for subtraction. **Projection** uses A cos θ + B sin θ, with θ in degrees. **Average** produces one coherent mean per channel and uses the mean X value. Use synchronized signals with compatible calibration. The viewer checks sample counts and sampling rates. Use **Create result spectra** to add independent output pages. Revisit the original pages to see the inputs. Arithmetic reads raw acquisition channels.
- **Templates** lets you choose which blocks to include or apply. The available blocks cover signal preparation, frequency band, window, baseline, effective P0/P1, pivot and integration settings as a separate JSON file. Arithmetic, data paths, regions and guesses stay with the project. Turn off phase comparison before saving a template if you want to keep the phase correction.

## Global fitting and analysis plots

Choose **Analyze > Joint fit** for two or more spectra. Draw a fit interval, add peak centers and set initial guesses. Each component has its own amplitude per trace. Choose **Free** for independent centers, **Shared** for one frequency per peak, **Linear** for frequency varying linearly with X or **Locked** for the selected frequencies. The center bounds are offsets from the guesses in mHz. Shared widths and phases link the corresponding peaks across all selected traces, including different channels. Choose a single channel first if that constraint would be inappropriate.

Use **Run joint fit**, then inspect **Components** and **Residuals**. The script's sign convention reports positive I0 and can shift the reported phase by 180° for a negative amplitude. The CSV includes approximate standard errors from the local least-squares Jacobian where available. These assume independent, equally weighted errors. Windowing and zero filling can correlate bins. Check warnings and residuals before interpreting a fit.

Use the analysis pane to change the Y metric and **Edit X axis** to enter experimental values. Choose a series and **Fit curve**. Linear results show the intercept and slope. The CSV and polynomial results use coefficients in increasing powers of X, with x^0 as the intercept. Decay, buildup, damped sine and Rabi use t = X − min(X). Frequencies are cycles per X unit and phases are radians. The Rabi model uses an offset plus a scaled sine squared. Check **Show curve residuals** to inspect deviations.

**Custom** accepts x, adjustable parameters a through f, pi, +, −, multiplication, division, double asterisk for powers, and sin, cos, exp, log, sqrt and abs. For example, enter `a + b * exp(-x / c)` and choose starting values for a, b and c. Export CSV to preserve the coefficients, RMS, selected series, measurement values and processing settings. Missing measurements are blank. Save the project or capture the analysis as a graph to retain the results.

## One series page and its traces

- For the direct 1D workflow, choose **Series**. Each key with at least two inputs gets a separate comparison.
- For a row-by-row overview, use **File > 2D series** on a folder of at least two compatible files. **Convert to spectra** converts that page into a stack and reveals the comparison controls. **File > Series** directly groups independent 1D files.
- In the toolbar choose **Single**, **Stack**, **Overlay** or **Map**. Map is an intensity view of the converted traces. You can change modes again without repeating conversion. The original HDF5 signals are processed by the same pipeline in every view. The viewer does not read vendor data.2d files or perform a transform along the series axis.
- In Zoom mode, click a row or a superimposed line to make it active. Shift + Up/Down or Shift + wheel browses traces, including in Active Spectrum mode. Ctrl/Cmd-click toggles individual selections. Shift-click selects a range. Right-click the plot for selection commands, **Show Selected**, **Show All**, and **Invert Order**. Use **Process all visible spectra** to clear the selection from the same menu.
- With the pointer over the plot, scroll to change intensity for all visible spectra. The intensity controls on the right change it by a factor of 1.5. Auto-fit can shift the baselines to keep peaks visible. Disable it for fixed baselines. **Reset intensity** on the right restores 1× global intensity.
- Open **Stacked > Settings** or right-click the plot to set top and bottom margins (5% by default), the stacked angle (0° by default) and **Clipped vertically**. **Auto-fit top and bottom** is on by default. It treats the top and bottom settings as minimum baseline margins and allows more space for positive and negative peaks in the visible range. Turn it off to keep exact baseline positions as you adjust intensity. When clipping is off, tall peaks may cross into neighboring rows. When it is on, each row clips both its trace and its fitted curves. The angle offsets the traces horizontally for viewing. Use 0° to compare peak positions against the same frequency grid. Superimposed mode has separate settings for the active line width and the opacity of other traces.
- Double-click a row with the Pointer or focus a row in Zoom mode and choose **Stacked > Adjust**. Drag the display gain slider, type a value or use the half and double buttons. Use Previous or Next to move between visible traces. **Reset trace** restores that trace to 1×.
- **Stacked > Normalize** matches each trace’s maximum magnitude in the visible range (Local) or full signal (Global). Select the reference under Stack Options. The real FFT uses complex magnitude as the reference so phase edits keep the intensity scale stable. As in the original plot, when the upper bound exceeds 0.1 Hz, the reference excludes frequencies below 0.1 Hz. Time traces use maximum absolute signal. Zero references are left unscaled. **Reset gains** restores global and individual gains and switches off normalization.
- Wheel intensity and display gain leave the numerical data unchanged. **Stacked > Adjust > Quantitative correction** is separate. Apply a frequency offset in Hz and an absolute intensity multiplier to one active trace. These settings affect measurements and fitted values. Reset both to return to the original coordinates and scale. The source HDF5 stays unchanged.
- Hidden spectra are excluded from default stack processing. Display order leaves the targets unchanged. Use the analysis panel's spectrum selector to target one trace where supported. The project saves the stack mode, focus, selection, hidden indices and display order. Thumbnails are reduced frequency previews of individual channels.
- A directory argument opens individual pages. Use the optional command-line switch --series or --matrix before the directory to start as a stack or row map.

## Build a native package

The desktop interface uses Rust, egui and wgpu. A local Python process runs the analysis with NumPy, h5py and SciPy over standard input and output. No browser or HTTP server is required.

Clone this repository or extract the ZIP from **Code > Download ZIP**. The supplied self-test reads a synthetic HDF5 signal, checks the dominant FFT frequency and integrates it. Source tests use the original sample files if available next to this checkout and otherwise generate synthetic data.

### macOS on Apple silicon

On macOS 14 or newer, install Xcode Command Line Tools, stable Rust and Python 3.9 or newer. From the project directory in an Apple silicon Terminal session, run `bash build-macos.command` with an internet connection. The build downloads the pinned arm64 runtime and wheels in **macos/runtime-lock.json** and checks their SHA-256 values before use. It runs the Rust and Python tests, signs the bundle locally, runs the packaged tests and writes **dist/SpinVista-macOS-Apple-Silicon.zip**. Extract the ZIP in Finder and open **START HERE.md** for the test command and sample stack launcher. Local signing does not include Apple notarization. The GitHub Actions workflow supports manual test builds. Pushing a version tag such as `v0.1.0` publishes both ZIPs and SHA-256 checksums to GitHub Releases after both platforms pass verification.

### Windows

Use Visual Studio C++ Build Tools, a Windows SDK and the stable MSVC Rust toolchain. Run build-windows.bat. Generated ZIP files go into dist. Both packages contain the compiled Rust interface and the processing runtime. The Windows build is unsigned.

### Verification

Run `cargo test --locked --release` and `python -m unittest discover -s engine` with the build environment active. The packaged executable accepts --self-test with no files for synthetic data or with a list of compatible files for real data integration checks.

## Contributors

- **[Jingyan Hsu](https://github.com/Jingyan-Hsu)** created SpinVista and leads its design and development.
- **ChatGPT (OpenAI)** assisted with coding, interface design, testing, and documentation.
