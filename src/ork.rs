//! OpenRocket `.ork` reader: only what the simulator needs (mass, diameter, motors).
//!
//! An `.ork` is a zip holding `rocket.ork`, which is XML. The Harvey Mudd models set the stage
//! mass by override ("with avionics, but no motor"), so that is the mass used here.

use anyhow::{bail, Context, Result};
use roxmltree::{Document, Node};
use std::io::{Cursor, Read};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct OrkMotor {
    pub manufacturer: String,
    pub designation: String,
    pub delay_s: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrkRocket {
    pub name: String,
    /// Rocket mass without motor, kg.
    pub mass_kg: f64,
    /// Largest outer diameter of the body, nose and transitions, m.
    pub diameter_m: f64,
    pub motors: Vec<OrkMotor>,
}

pub fn read_file(path: &Path) -> Result<OrkRocket> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {path:?}"))?;
    from_bytes(&bytes).with_context(|| format!("parsing {path:?}"))
}

pub fn from_bytes(bytes: &[u8]) -> Result<OrkRocket> {
    // Newer files are zipped; very old ones are plain XML.
    if bytes.starts_with(b"PK") {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut xml = String::new();
        zip.by_name("rocket.ork")
            .context("no rocket.ork inside the archive")?
            .read_to_string(&mut xml)?;
        from_xml(&xml)
    } else {
        from_xml(std::str::from_utf8(bytes)?)
    }
}

fn child<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn child_text<'a>(n: Node<'a, 'a>, tag: &str) -> Option<&'a str> {
    child(n, tag).and_then(|c| c.text()).map(str::trim)
}

fn child_f64(n: Node, tag: &str) -> Option<f64> {
    child_text(n, tag)?.parse().ok()
}

pub fn from_xml(xml: &str) -> Result<OrkRocket> {
    let doc = Document::parse(xml)?;
    let rocket = doc
        .descendants()
        .find(|n| n.has_tag_name("rocket"))
        .context("no <rocket> element")?;
    let name = child_text(rocket, "name").unwrap_or("unnamed").to_string();

    // `<stage number=".." active=".."/>` also appears inside motor configurations; the real stage
    // is the one that holds components.
    let stage = rocket
        .descendants()
        .find(|n| n.has_tag_name("stage") && child(*n, "subcomponents").is_some())
        .context("no <stage> with components")?;
    let overridden = child_text(stage, "overridesubcomponentsmass") == Some("true");
    let mass_kg = match (overridden, child_f64(stage, "overridemass")) {
        (true, Some(m)) if m > 0.0 => m,
        _ => bail!("stage mass is not overridden; summing component masses is not supported"),
    };

    let mut radius: f64 = 0.0;
    for n in rocket.descendants() {
        let tags: &[&str] = match n.tag_name().name() {
            "bodytube" => &["radius"],
            "nosecone" => &["aftradius"],
            "transition" => &["foreradius", "aftradius"],
            _ => continue,
        };
        for t in tags {
            if let Some(r) = child_f64(n, t) {
                radius = radius.max(r);
            }
        }
    }
    if radius <= 0.0 {
        bail!("no body radius found");
    }

    let mut motors: Vec<OrkMotor> = Vec::new();
    for n in rocket.descendants().filter(|n| n.has_tag_name("motor")) {
        let (Some(man), Some(des)) = (child_text(n, "manufacturer"), child_text(n, "designation"))
        else {
            continue;
        };
        let m = OrkMotor {
            manufacturer: man.to_string(),
            designation: des.to_string(),
            delay_s: child_f64(n, "delay"),
        };
        if !motors
            .iter()
            .any(|x| x.designation == m.designation && x.manufacturer == m.manufacturer)
        {
            motors.push(m);
        }
    }

    Ok(OrkRocket {
        name,
        mass_kg,
        diameter_m: 2.0 * radius,
        motors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const XML: &str = r#"<?xml version='1.0'?>
<openrocket><rocket><name>Test rocket</name>
  <motorconfiguration configid="a"><stage number="0" active="true"/></motorconfiguration>
  <subcomponents><stage>
  <overridemass>1.25</overridemass><overridesubcomponentsmass>true</overridesubcomponentsmass>
  <subcomponents>
    <nosecone><aftradius>0.0287</aftradius></nosecone>
    <bodytube><radius>0.0288</radius><subcomponents>
      <innertube><radius>auto</radius></innertube>
      <motormount><motor configid="a"><manufacturer>AeroTech</manufacturer>
        <designation>J270W</designation><delay>14.0</delay></motor>
        <motor configid="b"><manufacturer>AeroTech</manufacturer>
        <designation>J270W</designation><delay>14.0</delay></motor>
        <motor configid="c"><manufacturer>Cesaroni</manufacturer>
        <designation>J354</designation></motor></motormount>
    </subcomponents></bodytube>
  </subcomponents></stage></subcomponents></rocket></openrocket>"#;

    #[test]
    fn reads_mass_diameter_and_unique_motors() {
        let r = from_xml(XML).unwrap();
        assert_eq!(r.name, "Test rocket");
        assert_eq!(r.mass_kg, 1.25);
        assert!((r.diameter_m - 0.0576).abs() < 1e-12);
        assert_eq!(r.motors.len(), 2);
        assert_eq!(r.motors[0].designation, "J270W");
        assert_eq!(r.motors[0].delay_s, Some(14.0));
        assert_eq!(r.motors[1].delay_s, None);
    }

    #[test]
    fn reads_zipped_files() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("rocket.ork", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(XML.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        assert_eq!(from_bytes(buf.get_ref()).unwrap().mass_kg, 1.25);
    }

    #[test]
    fn refuses_models_without_a_mass_override() {
        let xml = XML.replace(
            "<overridesubcomponentsmass>true",
            "<overridesubcomponentsmass>false",
        );
        assert!(from_xml(&xml).is_err());
    }
}
