//! Externe programma's draaien (defaults, security, osascript, winget, reg, netsh...).
//!
//! Alles wat het systeem verandert of uitleest via een extern programma gaat via
//! een `Uitvoerder`, zodat tests het kunnen opnemen in plaats van uitvoeren.
//! Directe systeemaanroepen (Security-framework, DPAPI) mogen ook, maar zet ze
//! dan achter een eigen kleine trait in je eigen module zodat ze testbaar zijn.

use anyhow::{Context, Result};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uitvoer {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Uitvoer {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
    pub fn tekst(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
    pub fn fout(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

pub trait Uitvoerder: Send + Sync {
    /// Draai `prog` met `args`, optioneel met invoer op stdin. Wacht tot het klaar is.
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> Result<Uitvoer>;
}

/// Draait echt.
pub struct Echt;

impl Uitvoerder for Echt {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> Result<Uitvoer> {
        let mut cmd = Command::new(prog);
        cmd.args(args)
            .stdin(if invoer.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: geen zwart venster dat even opflitst.
            cmd.creation_flags(0x0800_0000);
        }
        let mut kind = cmd.spawn().with_context(|| format!("{prog} starten"))?;
        if let Some(data) = invoer {
            if let Some(mut stdin) = kind.stdin.take() {
                stdin.write_all(data)?;
            }
        }
        let uit = kind.wait_with_output()?;
        Ok(Uitvoer { code: uit.status.code().unwrap_or(-1), stdout: uit.stdout, stderr: uit.stderr })
    }
}

/// Neemt elke aanroep op en geeft een vooraf ingesteld antwoord. Voor tests.
#[derive(Default)]
pub struct Opname {
    pub aanroepen: Mutex<Vec<Vec<String>>>,
    /// (voorvoegsel van de opdrachtregel, antwoord). Het eerste dat past wint.
    pub antwoorden: Mutex<Vec<(String, Uitvoer)>>,
}

impl Opname {
    pub fn antwoord(&self, voorvoegsel: &str, stdout: &str) {
        self.antwoorden.lock().unwrap().push((
            voorvoegsel.to_string(),
            Uitvoer { code: 0, stdout: stdout.as_bytes().to_vec(), stderr: vec![] },
        ));
    }
    pub fn regels(&self) -> Vec<String> {
        self.aanroepen.lock().unwrap().iter().map(|r| r.join(" ")).collect()
    }
}

impl Uitvoerder for Opname {
    fn draai(&self, prog: &str, args: &[&str], _invoer: Option<&[u8]>) -> Result<Uitvoer> {
        let mut regel = vec![prog.to_string()];
        regel.extend(args.iter().map(|a| a.to_string()));
        let tekst = regel.join(" ");
        self.aanroepen.lock().unwrap().push(regel);
        for (voor, antw) in self.antwoorden.lock().unwrap().iter() {
            if tekst.starts_with(voor.as_str()) {
                return Ok(antw.clone());
            }
        }
        Ok(Uitvoer::default())
    }
}
