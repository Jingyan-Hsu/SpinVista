# SpinVista for Apple silicon

Requires an Apple M-series Mac running macOS 14 Sonoma or newer. The app includes its Rust interface, plotting tools, Python 3.13 runtime, NumPy, SciPy and h5py. No installation of Python or Rust is needed to run the app.

## Open the app

1. Transfer the intact ZIP to the Mac. Extract it in Finder so executable permissions are preserved.
2. Open **SpinVista.app**. You can move the app to Applications and keep the sample and test files in the extracted folder.
3. Drop your HDF5 files onto a blank page. Drop another file onto a spectrum to add it to a stack.

The distributed build is ad-hoc signed. It has no Developer ID signature or Apple notarization. macOS may block it. See [Apple’s guidance about opening downloaded apps](https://support.apple.com/en-us/102445). If you prefer to build locally, the source ZIP includes the Apple silicon build task.

## Run the automatic checks

In the extracted folder, open **Test SpinVista.command**. Alternatively, in Terminal run `bash "Test SpinVista.command"` from that folder. It checks the code signature, runs native self-tests, loads four synthetic HDF5 files and checks virtual keys, FFT, integration, tracking and fitting. A successful run ends with **All automatic checks passed.** The app must be beside the command or in Applications. To test another copy, pass the path to its .app as the first argument.

## Check the interface

Open **Open sample stack.command** to start with four X traces. The four demo files contain only synthetic X and Y signals. They are separate from your acquisitions.

- [ ] Switch between Stacked and Superimposed. All four traces should remain visible.
- [ ] Choose the pointer. Click a trace and adjust P0. Only that trace should change. Click a blank outer margin to return to all visible traces.
- [ ] In **File → Virtual keys**, name a key **Difference** and enter `X - Y`. All four samples should be compatible. Create the key.
- [ ] Under **By file**, confirm that each file has X, Y and fx Difference. Rename Difference to Delta. The other files should reflect the new name.
- [ ] Compare the Delta spectra. The 2 Hz component should remain, and the shared 3.5 Hz component should cancel.
- [ ] Save the project in a writable folder and reopen it. Keep the Samples folder in place so the source paths still resolve.

The automatic tests check the numerical pathway. Use the checklist to confirm your Mac’s display, file dragging and interaction behavior.
