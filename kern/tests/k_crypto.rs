use std::io::{Read, Write};
use verhuis_kern::crypto::*;

fn versleutel(sleutel: &Sleutel, data: &[u8]) -> Vec<u8> {
    let mut v = Versleutelaar::new(Vec::new(), sleutel, b"proef");
    v.write_all(data).unwrap();
    v.afsluiten().unwrap()
}

fn ontsleutel(sleutel: &Sleutel, data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut uit = vec![];
    Ontsleutelaar::new(data, sleutel, b"proef").read_to_end(&mut uit)?;
    Ok(uit)
}

/// Splits een stroom in voorvoegsel en frames (lengte plus inhoud).
fn frames(data: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let kop = data[..VOORVOEGSEL].to_vec();
    let mut rest = &data[VOORVOEGSEL..];
    let mut f = vec![];
    while !rest.is_empty() {
        let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        f.push(rest[..4 + n].to_vec());
        rest = &rest[4 + n..];
    }
    (kop, f)
}

fn inhoud(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 31 % 251) as u8).collect()
}

#[test]
fn rondgang_diverse_groottes() {
    let k = willekeurig::<32>();
    for n in [0, 1, 1000, FRAME - 1, FRAME, FRAME + 1, 3 * FRAME + 17] {
        let d = inhoud(n);
        let ct = versleutel(&k, &d);
        assert_eq!(ontsleutel(&k, &ct).unwrap(), d, "grootte {n}");
    }
    // Precies één vol frame is meteen het laatste frame.
    let (_, f) = frames(&versleutel(&k, &inhoud(FRAME)));
    assert_eq!(f.len(), 1);
    let (_, f) = frames(&versleutel(&k, &inhoud(FRAME + 1)));
    assert_eq!(f.len(), 2);
}

#[test]
fn verkeerde_sleutel_faalt() {
    let ct = versleutel(&willekeurig::<32>(), b"geheim");
    let e = ontsleutel(&willekeurig::<32>(), &ct).unwrap_err();
    assert!(is_ontsleutelfout(&e), "{e}");
}

#[test]
fn afkappen_faalt() {
    let k = willekeurig::<32>();
    let ct = versleutel(&k, &inhoud(2 * FRAME + 5));
    let (kop, f) = frames(&ct);
    assert_eq!(f.len(), 3);
    // Laatste frame weg.
    let mut kort = kop.clone();
    kort.extend(f[0].iter().chain(f[1].iter()));
    assert!(ontsleutel(&k, &kort).is_err());
    // Halverwege een frame afgekapt.
    assert!(ontsleutel(&k, &ct[..ct.len() - 10]).is_err());
    // Alleen het voorvoegsel.
    assert!(ontsleutel(&k, &kop).is_err());
    // Leeg.
    assert!(ontsleutel(&k, &[]).is_err());
}

#[test]
fn volgorde_en_wijziging_falen() {
    let k = willekeurig::<32>();
    let ct = versleutel(&k, &inhoud(3 * FRAME));
    let (kop, f) = frames(&ct);
    assert_eq!(f.len(), 3);
    let mut wissel = kop.clone();
    for i in [1, 0, 2] {
        wissel.extend(&f[i]);
    }
    assert!(ontsleutel(&k, &wissel).is_err());
    // Eén bit omgedraaid.
    let mut kapot = ct.clone();
    kapot[VOORVOEGSEL + 100] ^= 1;
    assert!(ontsleutel(&k, &kapot).is_err());
    // Een ander voorvoegsel.
    let mut ander = ct.clone();
    ander[0] ^= 1;
    assert!(ontsleutel(&k, &ander).is_err());
}

#[test]
fn leest_niet_voorbij_het_laatste_frame() {
    let k = willekeurig::<32>();
    let mut ct = versleutel(&k, b"bericht");
    ct.extend_from_slice(b"daarna");
    let mut r = &ct[..];
    let mut uit = vec![];
    Ontsleutelaar::new(&mut r, &k, b"proef").read_to_end(&mut uit).unwrap();
    assert_eq!(uit, b"bericht");
    assert_eq!(r, b"daarna");
}

#[test]
fn verzegel_en_open() {
    let k = willekeurig::<32>();
    let ct = verzegel(&k, b"a", b"hallo");
    assert_eq!(open(&k, b"a", &ct).unwrap(), b"hallo");
    assert!(open(&k, b"b", &ct).is_err(), "andere aad moet falen");
}

#[test]
fn spake2_zelfde_en_andere_code() {
    let v = Handdruk::start(Rol::Verzender, "123456");
    let o = Handdruk::start(Rol::Ontvanger, "123 456");
    let (vb, ob) = (v.bericht.clone(), o.bericht.clone());
    let sv = v.af(&ob).unwrap();
    let so = o.af(&vb).unwrap();
    assert_eq!(sv.heen, so.heen);
    assert_eq!(sv.terug, so.terug);
    assert_ne!(sv.heen, sv.terug);
    assert!(gelijk(&sv.bewijs_verzender, &so.bewijs_verzender));

    let v = Handdruk::start(Rol::Verzender, "123456");
    let o = Handdruk::start(Rol::Ontvanger, "654321");
    let (vb, ob) = (v.bericht.clone(), o.bericht.clone());
    let sv = v.af(&ob).unwrap();
    let so = o.af(&vb).unwrap();
    assert!(!gelijk(&sv.bewijs_verzender, &so.bewijs_verzender));
}

#[test]
fn cijfercode() {
    for _ in 0..100 {
        let c = nieuwe_cijfercode();
        assert_eq!(c.len(), 6);
        assert!(c.chars().all(|c| c.is_ascii_digit()));
    }
}

#[test]
fn argon2id_wachtwoord() {
    let zout = willekeurig::<16>();
    let p = Argon2Param { geheugen_kib: 8 * 1024, rondes: 1, parallel: 1 };
    let a = sleutel_uit_wachtwoord("paard batterij", &zout, p).unwrap();
    let b = sleutel_uit_wachtwoord("paard batterij", &zout, p).unwrap();
    let c = sleutel_uit_wachtwoord("paard batterij!", &zout, p).unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(sleutel_uit_wachtwoord("x", &zout, Argon2Param { geheugen_kib: u32::MAX, rondes: 1, parallel: 1 }).is_err());
}

#[test]
fn internetcode_invoer_en_afleiding() {
    let c = InternetCode::nieuw();
    let t = c.als_tekst().to_string();
    assert_eq!(t.len(), 20);
    let w = c.weergave();
    assert_eq!(w.len(), 23);
    assert_eq!(w.matches('-').count(), 3);
    // Kleine letters, spaties en streepjes maken niet uit.
    let rommelig = format!(" {} ", w.to_lowercase().replace('-', " - "));
    assert_eq!(InternetCode::lees(&rommelig).unwrap(), c);
    // O is 0, I en L zijn 1.
    let a = InternetCode::lees("O0000-IIIII-LLLLL-11111").unwrap();
    assert_eq!(a.als_tekst(), "00000111111111111111");
    assert!(InternetCode::lees("ABCDE").is_err());
    assert!(InternetCode::lees("UUUUU-UUUUU-UUUUU-UUUUU").is_err(), "U zit niet in Crockford");
    // Vast: zelfde code, zelfde id en sleutel; id is 16 bytes hex.
    assert_eq!(a.zending_id(), InternetCode::lees("00000111111111111111").unwrap().zending_id());
    assert_eq!(a.zending_id().len(), 32);
    assert_ne!(a.zending_id(), c.zending_id());
    assert_ne!(a.sleutel(), c.sleutel());
}
