//! Thread-safety tests: concurrent generate and decode must not panic.
//!
//! PRD 5.2 requires thread safety for all public API functions.

use std::thread;

mod common;

use common::QR;

#[test]
fn concurrent_generate_does_not_panic() -> Result<(), Box<dyn std::error::Error>> {
    let handles: Vec<_> = (0..8)
        .map(|i| {
            thread::spawn(move || {
                let content = format!("thread-{i}");
                QR.generate_png(&content, 256)
            })
        })
        .collect();

    for handle in handles {
        let result = handle.join().map_err(|_| "thread must not panic")?;
        assert!(result.is_ok(), "generate_png must succeed: {:?}", result.err());
    }
    Ok(())
}

#[test]
fn concurrent_decode_does_not_panic() -> Result<(), Box<dyn std::error::Error>> {
    let png = QR.generate_png("concurrent decode", 256)?;

    let handles: Vec<_> = (0..8)
        .map(|_| {
            let data = png.clone();
            thread::spawn(move || QR.decode(&data))
        })
        .collect();

    for handle in handles {
        let result = handle.join().map_err(|_| "thread must not panic")?;
        let scan = result?;
        assert_eq!(scan.content, "concurrent decode");
    }
    Ok(())
}

#[test]
fn concurrent_mixed_operations() -> Result<(), Box<dyn std::error::Error>> {
    let png = QR.generate_png("mixed ops", 256)?;

    let handles: Vec<_> = (0..8)
        .map(|i| {
            let data = png.clone();
            thread::spawn(move || {
                if i % 2 == 0 {
                    let content = format!("gen-{i}");
                    QR.generate_png(&content, 256).map(|_| ())
                } else {
                    QR.decode(&data).map(|_| ())
                }
            })
        })
        .collect();

    for handle in handles {
        let result = handle.join().map_err(|_| "thread must not panic")?;
        assert!(result.is_ok(), "mixed operation must succeed: {:?}", result.err());
    }
    Ok(())
}
