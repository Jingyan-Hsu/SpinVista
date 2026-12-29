use super::*;

#[test]
fn voltage_axis_requires_voltage_suffix() {
    assert_eq!(voltage(Path::new("222336_ZF_ZF_Y_8.0V.h5")), Some(8.));
    assert_eq!(voltage(Path::new("experiment_-0.2V.hdf5")), Some(-0.2));
    assert_eq!(voltage(Path::new("222336_ZF_ZF_Y_8.0.h5")), None);
}
#[test]
fn project_restores_keys_paths_and_independent_regions() {
    let root = std::env::current_dir().unwrap();
    let mut d = Document::default();
    d.list.push(Entry {
        thumbnail: Vec::new(),
        path: root.join("series").join("alpha.h5"),
        selected: true,
        x: 0.25,
    });
    d.keys = vec!["X".into(), "Z".into()];
    d.phase = 30.;
    d.stack = false;
    d.params.ZF = 4;
    d.set("integral", [1., 2.]);
    d.tab = "fft_amp".into();
    d.set("integral", [2., 3.]);
    let bytes = serde_json::to_vec(&d.for_save(&root)).unwrap();
    let mut restored: Document = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(restored.list[0].path.to_str().unwrap(), "series/alpha.h5");
    restored.resolve(&root);
    assert_eq!(restored.list[0].path, d.list[0].path);
    assert_eq!(restored.keys, d.keys);
    assert_eq!(restored.params, d.params);
    assert_eq!(restored.get("integral"), Some([2., 3.]));
    restored.tab = "fft_real".into();
    assert_eq!(restored.get("integral"), Some([1., 2.]));
    assert_eq!(restored.phase, 30.);
    assert!(!restored.stack);
}
#[test]
fn settings_match_original() {
    let p = serde_json::to_value(Params::default()).unwrap();
    assert_eq!(p["ZF"], 1);
    assert_eq!(p["window_size"], 4);
    assert_eq!(p["rescale_data"], true);
    assert_eq!(p["DC_removing"], true);
    assert_eq!(p["savgol_dc_block"], false);
    assert_eq!(p["ave_time"], 2.0);
}

#[test]
fn pivot_and_bypass_apply_to_both_phase_terms() {
    let mut d = Document {
        phase: 30.,
        ..Default::default()
    };
    d.lab.delay = 250.;
    d.lab.pivot = 1.5;
    for (hz, degrees) in [(0.5, -60.), (1.5, 30.), (2.5, 120.)] {
        assert!((d.angle(hz).to_degrees() - degrees).abs() < 1e-10);
    }
    d.phase_bypassed = true;
    assert_eq!(d.angle(2.5), 0.);
}

#[test]
fn tracking_export_reports_width_and_missing_values() {
    let mut v = Viewer::new(&Context::default(), vec![]);
    v.doc.list.push(Entry {
        path: "s.h5".into(),
        selected: true,
        x: 1.,
        thumbnail: vec![],
    });
    v.doc.keys = vec!["X".into()];
    v.traces.push(Trace {
        label: "s.h5 / X".into(),
        ..Default::default()
    });
    v.set_mode(Mode::Track);
    let mut row = json!({"index":0,"components":[{"f0":1.5,"height":3.,"FWHM_mHz":42.},{"f0":1.75,"height":6.}]});
    analysis::derived(&mut row);
    assert_eq!(row["gap"], 250.);
    assert_eq!(row["ratio"], 2.);
    row["components"][1] = Value::Null;
    analysis::derived(&mut row);
    assert!(row["gap"].is_null());
    v.rows.push(row);
    let file = std::env::temp_dir().join(format!("zulf-test-{}.csv", std::process::id()));
    v.export(&file).unwrap();
    let mut r = csv::Reader::from_path(&file).unwrap();
    let h = r.headers().unwrap().clone();
    let col = |field: &str| h.iter().position(|key| key == field).unwrap();
    let data: Vec<_> = r.records().map(|r| r.unwrap()).collect();
    assert_eq!(data.len(), 2);
    assert_eq!(&data[0][col("half_prominence_width_mHz")], "42.0");
    assert_eq!(&data[0][col("gap_mHz")], "");
    assert_eq!(&data[1][col("f0_Hz")], "");
    drop(r);
    std::fs::remove_file(file).unwrap();
}
