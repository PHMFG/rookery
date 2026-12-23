use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::Erro;

const ESPERAR_O_FIM_DA_ENTRADA: &str = "read -r _; exec \"$@\"";

pub(crate) fn agendar(app: &Path) -> Result<(), Erro> {
    let ajudante = Command::new("/bin/sh")
        .args(["-c", ESPERAR_O_FIM_DA_ENTRADA, "sh", "/usr/bin/open", "-n"])
        .arg(app)
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|causa| Erro::Programa {
            nome: "sh",
            causa: causa.to_string(),
        })?;
    deixar_entrada_aberta_ate_este_programa_fechar(ajudante.stdin);
    Ok(())
}

fn deixar_entrada_aberta_ate_este_programa_fechar<T>(entrada: T) {
    std::mem::forget(entrada);
}
