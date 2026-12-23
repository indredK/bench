//! Explicit local artifact checks. No WebView, credentials or production application state.
use super::super::manifest::EXT_DISABLED_MARKER;
use super::*;

pub(super) fn verify_release() {
    let input = |name| std::env::var(name).expect("missing release verification input");
    let raw = fs::read(input("BENCH_TEST_REGISTRY")).unwrap();
    let doc: RegistryDoc = serde_json::from_slice(&raw).unwrap();
    registry::validate_registry_doc(&doc).unwrap();
    let id = input("BENCH_TEST_PLUGIN_ID");
    let item = doc.extensions.iter().find(|e| e.id == id).unwrap();
    let release = item.versions.first().unwrap();
    assert!(!release.yanked && registry::revoke_hit(&doc, &id, &release.version).is_none());
    let root = PathBuf::from(input("BENCH_TEST_STAGE"));
    fs::create_dir(&root).expect("choose a new directory, never an existing installation");
    let staging = root.join("candidate");
    fs::create_dir(&staging).unwrap();
    let manifest = verify_staged_package(
        Path::new(&input("BENCH_TEST_ARCHIVE")),
        &staging,
        &id,
        &release.version,
        release,
        env!("CARGO_PKG_VERSION"),
        None,
        true,
    )
    .unwrap();
    if std::env::var_os("BENCH_TEST_DISCOVERY").is_some() {
        let info = item
            .discovery()
            .expect("missing or stale discovery metadata");
        assert_eq!(info.version, release.version);
        assert_eq!(
            info.platforms,
            manifest
                .platforms
                .clone()
                .unwrap_or_else(|| vec!["macos".into(), "windows".into()])
        );
        assert!(!info.aliases.is_empty() && !info.tags.is_empty() && !info.categories.is_empty());
        println!("Discovery binding and manifest platforms matched");
    }
    let text = fs::read_to_string(staging.join(MANIFEST_FILE)).unwrap();
    let canonical = signature::canonical_manifest_text(&text).unwrap();
    let receipt = records::Receipt {
        source_id: uuid::Uuid::new_v4().to_string(),
        location_hash: records::digest(registry::OFFICIAL_REGISTRY_URL),
        manifest_hash: Some(records::digest(&canonical)),
        official: true,
        plugin_id: id.clone(),
        version: release.version.clone(),
        sha256: release.sha256.clone(),
        signer: None,
        channel: "market".into(),
    };
    receipt.verify_open(&manifest, &canonical).unwrap();
    assert!(receipt.verify_open(&manifest, "changed").is_err());

    let Ok(previous_version) = std::env::var("BENCH_TEST_PREVIOUS_VERSION") else {
        return;
    };
    let previous = item
        .versions
        .iter()
        .find(|v| v.version == previous_version)
        .unwrap();
    assert!(!previous.yanked && registry::revoke_hit(&doc, &id, &previous.version).is_none());
    assert_ne!(previous.version, release.version);
    assert!(super::super::manifest::semver_at_least(
        &release.version,
        &previous.version
    ));
    if let Ok(path) = std::env::var("BENCH_TEST_PREVIOUS_REGISTRY") {
        let historical: RegistryDoc = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        registry::validate_registry_doc(&historical).unwrap();
        let old = historical
            .extensions
            .iter()
            .find(|entry| entry.id == id)
            .unwrap();
        assert_eq!(old.versions.first(), Some(previous));
        assert!(registry::revoke_hit(&historical, &id, &previous.version).is_none());
        super::super::runtime::verify_history(&root.with_extension("runtime"), old, item);
    }
    let initial = root.join("initial");
    let installed = root.join("installed");
    let older = verify_staged_package(
        Path::new(&input("BENCH_TEST_PREVIOUS_ARCHIVE")),
        &initial,
        &id,
        &previous.version,
        previous,
        env!("CARGO_PKG_VERSION"),
        None,
        true,
    )
    .unwrap();
    let records_dir = root.join("records");
    let old_text = fs::read_to_string(initial.join(MANIFEST_FILE)).unwrap();
    let old_canonical = signature::canonical_manifest_text(&old_text).unwrap();
    let previous_receipt = records::Receipt {
        version: previous.version.clone(),
        sha256: previous.sha256.clone(),
        manifest_hash: Some(records::digest(&old_canonical)),
        ..receipt.clone()
    };
    extraction::promote_staged_bundle(&initial, &installed, || {
        previous_receipt.persist_at(&records_dir)
    })
    .unwrap();
    let verify_receipt = |expected: &records::Receipt, bundle: &ExtensionManifest, text: &str| {
        let stored = records::Receipt::read_at(&records_dir, &id)
            .unwrap()
            .unwrap();
        assert_eq!(&stored, expected);
        stored.verify_open(bundle, text).unwrap();
        assert_eq!(
            fs::read_to_string(records_dir.join(&id).join("version")).unwrap(),
            expected.version
        );
    };
    verify_receipt(&previous_receipt, &older, &old_canonical);
    let foreign = records::Receipt {
        source_id: uuid::Uuid::new_v4().to_string(),
        ..receipt.clone()
    };
    assert!(foreign.persist_at(&records_dir).is_err());
    verify_receipt(&previous_receipt, &older, &old_canonical);
    let marker = installed.join(EXT_DISABLED_MARKER);
    fs::write(&marker, "").unwrap();
    let verify_current = |expected: &ExtensionManifest| {
        let raw = fs::read_to_string(installed.join(MANIFEST_FILE)).unwrap();
        assert_eq!(&ExtensionManifest::parse(&raw).unwrap(), expected);
        integrity::verify_bundle_integrity(&installed, expected).unwrap();
        assert!(marker.is_file());
    };
    verify_current(&older);
    let denied = root.with_extension("capacity");
    fs::create_dir(&denied).expect("use a new path for the capacity check");
    let error = extraction::extract_with_capacity(
        Path::new(&input("BENCH_TEST_ARCHIVE")),
        &denied,
        &ExtractLimits::default(),
        |_| Ok(0),
    )
    .unwrap_err();
    assert_eq!(error.code, "MARKET_SPACE_LOW");
    assert_eq!(fs::read_dir(&denied).unwrap().count(), 0);
    verify_current(&older);
    println!("Zero capacity refused before extraction; previous bundle intact");
    let mut reached_record = false;
    let failure = extraction::promote_staged_bundle(&staging, &installed, || {
        reached_record = true;
        verify_current(&manifest);
        receipt.verify_failed_write(&records_dir, &records_dir.join(&id))
    });
    assert!(reached_record && failure.is_err());
    verify_receipt(&previous_receipt, &older, &old_canonical);
    verify_current(&older);
    integrity::verify_bundle_integrity(&staging, &manifest).unwrap();
    extraction::promote_staged_bundle(&staging, &installed, || {
        verify_current(&manifest);
        receipt.verify_open(&manifest, &canonical)?;
        receipt.persist_at(&records_dir)
    })
    .unwrap();
    verify_current(&manifest);
    verify_receipt(&receipt, &manifest, &canonical);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    println!("Foreign source refused; on-disk receipt and watermark restored and retried");
    println!(
        "Verified {} -> {} with rollback and retry",
        previous.version, release.version
    );
}
