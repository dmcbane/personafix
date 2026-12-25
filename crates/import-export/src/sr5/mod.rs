pub mod map;
pub mod parse;

use std::path::Path;

use crate::error::{ImportError, ImportResult};
use parse::Chum5Character;

pub fn parse_file(path: &Path) -> ImportResult<Chum5Character> {
    let xml = std::fs::read_to_string(path)?;
    parse_str(&xml)
}

pub fn parse_str(xml: &str) -> ImportResult<Chum5Character> {
    let mut chum: Chum5Character = quick_xml::de::from_str(xml).map_err(ImportError::Xml)?;
    chum.raw = personafix_data::catalog::xml_to_json(xml)?;
    Ok(chum)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_CHUM5: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<character>
  <name>Test Runner</name>
  <metatype>Human</metatype>
  <prioritymetatype>E</prioritymetatype>
  <priorityattributes>B</priorityattributes>
  <priorityspecial>E</priorityspecial>
  <priorityskills>A</priorityskills>
  <priorityresources>C</priorityresources>
  <magenabled>false</magenabled>
  <adept>false</adept>
  <magician>false</magician>
  <technomancer>false</technomancer>
  <nuyen>5000</nuyen>
  <karma>5</karma>
  <totalkarma>50</totalkarma>
  <attributes>
    <attribute><name>BOD</name><base>4</base><karma>0</karma></attribute>
    <attribute><name>AGI</name><base>6</base><karma>0</karma></attribute>
    <attribute><name>REA</name><base>4</base><karma>0</karma></attribute>
    <attribute><name>STR</name><base>3</base><karma>0</karma></attribute>
    <attribute><name>WIL</name><base>3</base><karma>0</karma></attribute>
    <attribute><name>LOG</name><base>3</base><karma>0</karma></attribute>
    <attribute><name>INT</name><base>4</base><karma>0</karma></attribute>
    <attribute><name>CHA</name><base>3</base><karma>0</karma></attribute>
    <attribute><name>EDG</name><base>3</base><karma>0</karma></attribute>
    <attribute><name>MAG</name><base>0</base><karma>0</karma></attribute>
    <attribute><name>RES</name><base>0</base><karma>0</karma></attribute>
  </attributes>
  <newskills>
    <skills>
      <skill>
        <suid>abc123</suid>
        <name>Pistols</name>
        <base>6</base>
        <karma>0</karma>
        <spec>Heavy Pistols</spec>
        <specs></specs>
      </skill>
    </skills>
    <knoskills>
      <skill>
        <name>English</name>
        <base>6</base>
        <karma>0</karma>
        <category>Language</category>
      </skill>
    </knoskills>
  </newskills>
  <qualities></qualities>
  <cyberwares></cyberwares>
  <spells></spells>
  <powers></powers>
  <complexforms></complexforms>
  <contacts></contacts>
  <weapons></weapons>
  <armors></armors>
  <gears></gears>
  <vehicles></vehicles>
</character>"#;

    #[test]
    fn test_parse_minimal_chum5() {
        let chum = parse_str(MINIMAL_CHUM5).expect("parse should succeed");
        assert_eq!(chum.name, "Test Runner");
        assert_eq!(chum.metatype, "Human");
        assert_eq!(chum.attributes.items.len(), 11);
        let bod = chum
            .attributes
            .items
            .iter()
            .find(|a| a.name == "BOD")
            .unwrap();
        assert_eq!(bod.total(), 4);
        assert_eq!(chum.newskills.skills.items.len(), 1);
        assert_eq!(chum.newskills.skills.items[0].name, "Pistols");
        assert_eq!(chum.newskills.skills.items[0].base, "6");
        assert_eq!(
            chum.newskills.skills.items[0].spec_names(),
            vec!["Heavy Pistols"]
        );
        assert_eq!(chum.newskills.knoskills.items.len(), 1);
        assert_eq!(chum.newskills.knoskills.items[0].name, "English");
    }

    /// Chummer5a writes `<priorityskills>` twice: first the priority letter, later the
    /// list of skills granted by the chosen magic talent (often empty).
    #[test]
    fn duplicate_priorityskills_keeps_the_priority_letter() {
        for second in [
            "<priorityskills />",
            "<priorityskills><priorityskill>Spellcasting</priorityskill></priorityskills>",
        ] {
            let xml = format!(
                "<character><priorityskills>B,3</priorityskills>\
                 <priorityresources>E,0</priorityresources>\
                 <prioritytalent>Adept</prioritytalent>{second}<name>Cerri</name></character>"
            );
            let chum = parse_str(&xml).expect("duplicate priorityskills should parse");
            assert_eq!(chum.priority_skills(), "B,3");
            assert_eq!(chum.name, "Cerri");
        }
    }

    /// Every character file shipped with Chummer5a's own test-suite must parse.
    #[test]
    #[ignore = "requires vendor/chummer5a; run with: cargo test -- --ignored"]
    fn parses_every_chummer5a_test_character() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/chummer5a/Chummer.Tests/TestFiles");
        let mut count = 0;
        let mut failures = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("vendor/chummer5a test files") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("chum5") {
                continue;
            }
            count += 1;
            let file = path.file_name().unwrap().to_string_lossy().to_string();
            match parse_file(&path) {
                Err(e) => failures.push(format!("{file}: {e}")),
                Ok(c) if c.metatype.is_empty() => failures.push(format!("{file}: no metatype")),
                Ok(c) if c.attributes.items.is_empty() => {
                    failures.push(format!("{file}: no attributes"))
                }
                Ok(_) => {}
            }
        }
        assert!(count > 0, "no .chum5 files found in {}", dir.display());
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
