//! Live tests against the real NAPA API.
//!
//! They are `#[ignore]`d so `cargo test` stays offline; run them explicitly:
//!
//! ```sh
//! cargo test --test live -- --ignored --nocapture
//! ```

use napa_rs::{NapaClient, Result};

fn client() -> NapaClient {
    let mut c = NapaClient::new();
    c.set_min_interval(std::time::Duration::from_millis(100));
    c
}

#[test]
#[ignore = "hits the live NAPA API"]
fn regions_cover_all_of_tanzania() -> Result<()> {
    let c = client();
    let regions = c.regions()?;
    assert_eq!(regions.len(), 31, "Tanzania has 31 regions");

    let names: Vec<&str> = regions.iter().map(|r| r.name.as_str()).collect();
    // NB: Zanzibar was split into 5 regions by the 2022 reorganisation, so
    // there is no single "ZANZIBAR" region any more.
    for want in [
        "DAR ES SALAAM",
        "ARUSHA",
        "DODOMA",
        "MJINI MAGHARIBI",
        "KASKAZINI PEMBA",
        "KUSINI UNGUJA",
    ] {
        assert!(
            names.iter().any(|n| n.eq_ignore_ascii_case(want)),
            "missing region {want}"
        );
    }
    // every region carries its 2-digit postcode
    for r in &regions {
        assert!(r.postcode_str().is_some(), "{} has no postcode", r.name);
    }
    Ok(())
}

#[test]
#[ignore = "hits the live NAPA API"]
fn full_chain_reaches_an_address_code() -> Result<()> {
    let c = client();
    let dar = c
        .regions()?
        .into_iter()
        .find(|r| r.name.eq_ignore_ascii_case("DAR ES SALAAM"))
        .expect("dar");

    let district = c.districts(dar.id)?.into_iter().next().expect("district");
    assert!(district.postcode_str().is_some());

    let ward = c.wards(district.id)?.into_iter().next().expect("ward");
    let pc = ward.postcode_str().expect("ward postcode");
    assert_eq!(pc.len(), 5, "ward postcode should be 5 digits, got {pc}");

    let street = c.streets(ward.id)?.into_iter().next().expect("mtaa");
    let roads = c.roads(street.id)?;
    assert!(!roads.is_empty(), "no roads under mtaa {}", street.name);

    let road = &roads[0];
    let addresses = c.addresses(road.id)?;
    assert!(!addresses.is_empty(), "no addresses under road {}", road.name);

    let a = &addresses[0];
    let code = a.address_code().expect("address code");
    assert!(
        code.starts_with(&pc),
        "address code {code} should start with the ward postcode {pc}"
    );
    Ok(())
}

#[test]
#[ignore = "hits the live NAPA API"]
fn drill_returns_the_whole_ward_road_set() -> Result<()> {
    let c = client();
    let dar = c
        .regions()?
        .into_iter()
        .find(|r| r.name.eq_ignore_ascii_case("DAR ES SALAAM"))
        .expect("dar");
    let district = c.districts(dar.id)?.into_iter().next().expect("district");
    let ward = c.wards(district.id)?.into_iter().next().expect("ward");

    // roads of the ward, aggregated over all of its mtaa
    let aggregated = c.roads_of_ward(ward.id)?;
    // the same roads, fetched mtaa by mtaa
    let mut per_street = 0usize;
    for s in c.streets(ward.id)? {
        per_street += c.roads(s.id)?.len();
    }
    assert!(
        aggregated.len() >= per_street,
        "drill returned {} roads but the per-mtaa sum is {}",
        aggregated.len(),
        per_street
    );
    Ok(())
}

#[test]
#[ignore = "hits the live NAPA API"]
fn unknown_ids_do_not_panic() -> Result<()> {
    let c = client();
    // should be an error (404/500), not a panic
    let _ = c.roads(999_999_999);
    let _ = c.addresses(999_999_999);
    let _ = c.streets(999_999_999);
    Ok(())
}
