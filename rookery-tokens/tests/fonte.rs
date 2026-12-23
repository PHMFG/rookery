use rookery_tokens::{
    Cor, Marca, Modo, Tema, altura, celula, curva, espaco, frente, raio, tempo, texto,
};
use serde_json::Value;

fn fonte() -> Value {
    serde_json::from_str(include_str!("../../docs/tokens.json")).expect("tokens.json é válido")
}

fn cor(fonte: &Value, caminho: &str) -> Cor {
    let valor = fonte.pointer(&format!("/{caminho}/$value")).expect(caminho);
    if let Some(referencia) = valor.as_str() {
        let alvo = referencia.trim_matches(['{', '}']).replace('.', "/");
        return cor(fonte, &alvo);
    }
    let hex = valor["hex"].as_str().expect("cor tem hex");
    let base = Cor::hex(u32::from_str_radix(&hex[1..], 16).expect("hex válido"));
    match valor["alpha"].as_f64() {
        Some(alfa) => base.com_opacidade((alfa * 100.0).round() as u8),
        None => base,
    }
}

fn numero(fonte: &Value, caminho: &str) -> f64 {
    fonte
        .pointer(&format!("/{caminho}/$value/value"))
        .and_then(Value::as_f64)
        .expect(caminho)
}

#[test]
fn cores_dos_dois_modos_sao_as_da_fonte() {
    let fonte = fonte();
    for (modo, nome) in [(Modo::Claro, "claro"), (Modo::Escuro, "escuro")] {
        let tema = Tema::novo(&Marca::NEUTRA, modo);
        for (atual, caminho) in [
            (tema.fundo.painel, "fundo/painel"),
            (tema.fundo.recuo, "fundo/recuo"),
            (tema.fundo.controle, "fundo/controle"),
            (tema.fundo.controle_hover, "fundo/controle-hover"),
            (tema.fundo.flutuante, "fundo/flutuante"),
            (tema.fundo.inverso, "fundo/inverso"),
            (tema.fundo.veu, "fundo/veu"),
            (tema.texto.forte, "texto/forte"),
            (tema.texto.medio, "texto/medio"),
            (tema.texto.fraco, "texto/fraco"),
            (tema.texto.inverso, "texto/inverso"),
            (tema.borda.sutil, "borda/sutil"),
            (tema.borda.forte, "borda/forte"),
            (tema.borda.amostra, "borda/amostra"),
            (tema.selo.fundo, "selo/fundo"),
            (tema.selo.texto, "selo/texto"),
            (tema.sinal.erro, "sinal/erro"),
            (tema.sinal.ok, "sinal/ok"),
        ] {
            assert_eq!(
                atual,
                cor(&fonte, &format!("tema/{nome}/{caminho}")),
                "{nome}/{caminho}"
            );
        }
    }
}

#[test]
fn medidas_sao_as_da_fonte() {
    let fonte = fonte();
    for (atual, caminho) in [
        (raio::CELULA, "raio/celula"),
        (raio::CONTROLE, "raio/controle"),
        (raio::FLUTUANTE, "raio/flutuante"),
        (raio::PAINEL, "raio/painel"),
        (raio::JANELA, "raio/janela"),
        (espaco::E2, "espaco/2"),
        (espaco::E32, "espaco/32"),
        (altura::CHIP, "altura/chip"),
        (altura::CONTROLE, "altura/controle"),
        (altura::CONTROLE_GRANDE, "altura/controle-g"),
        (altura::ICONE, "altura/icone"),
        (celula::MOVIMENTO, "celula/movimento"),
        (celula::ICONE, "celula/icone"),
    ] {
        assert_eq!(f64::from(atual), numero(&fonte, caminho), "{caminho}");
    }
}

#[test]
fn tempos_sao_os_da_fonte() {
    let fonte = fonte();
    for (atual, caminho) in [
        (tempo::BATIDA, "tempo/batida"),
        (tempo::TEXTO, "tempo/texto"),
        (tempo::RESPOSTA, "tempo/resposta"),
        (tempo::DESLIZE, "tempo/deslize"),
        (tempo::TROCA, "tempo/troca"),
        (tempo::AVISO, "tempo/aviso"),
        (tempo::CONTEUDO, "tempo/conteudo"),
        (tempo::TRAVESSIA, "tempo/travessia"),
        (tempo::MARCA, "tempo/marca"),
        (tempo::ESPERA, "tempo/espera"),
    ] {
        let milissegundos = atual.as_secs_f64() * 1000.0;
        assert!(
            (milissegundos - numero(&fonte, caminho)).abs() < 0.01,
            "{caminho}"
        );
    }
}

#[test]
fn curvas_sao_as_da_fonte() {
    let fonte = fonte();
    for (atual, nome) in [
        (curva::S, "s"),
        (curva::FREADA, "freada"),
        (curva::ARRANCADA, "arrancada"),
        (curva::MOLA, "mola"),
        (curva::MOLA_CURTA, "mola-curta"),
    ] {
        let escrita: Vec<f32> = fonte["curva"][nome]["$value"]
            .as_array()
            .expect(nome)
            .iter()
            .filter_map(|ponto| ponto.as_f64().map(|ponto| ponto as f32))
            .collect();
        assert_eq!(
            [atual.x1, atual.y1, atual.x2, atual.y2],
            escrita.as_slice(),
            "{nome}"
        );
    }
}

#[test]
fn frentes_sao_as_da_fonte() {
    let fonte = fonte();
    for (atual, nome) in [
        (frente::PEQUENA, "pequena"),
        (frente::MEDIA, "media"),
        (frente::JANELA, "janela"),
    ] {
        let escrita = fonte["frente"][nome]["$value"].as_f64();
        assert_eq!(Some(f64::from(atual)), escrita, "{nome}");
    }
}

#[test]
fn tamanhos_de_texto_sao_os_da_fonte() {
    let fonte = fonte();
    for (estilo, nome) in [
        (texto::MARCA_GRANDE, "marca-grande"),
        (texto::MARCA_MEDIA, "marca-media"),
        (texto::MARCA_PEQUENA, "marca-pequena"),
        (texto::TITULO_GRANDE, "titulo-g"),
        (texto::TITULO_MEDIO, "titulo-m"),
        (texto::TITULO_PEQUENO, "titulo-p"),
        (texto::CORPO_GRANDE, "corpo-g"),
        (texto::CORPO_MEDIO, "corpo-m"),
        (texto::ROTULO_MEDIO, "rotulo-m"),
        (texto::ROTULO_PEQUENO, "rotulo-p"),
    ] {
        let valor = &fonte["tipo"][nome]["$value"];
        assert_eq!(
            valor["fontSize"]["value"].as_f64(),
            Some(f64::from(estilo.tamanho)),
            "{nome}"
        );
        assert_eq!(
            valor["fontWeight"].as_u64(),
            Some(u64::from(estilo.peso)),
            "{nome}"
        );
    }
}

#[test]
fn texto_sobre_fundo_passa_de_4_5_nos_dois_modos() {
    for modo in [Modo::Claro, Modo::Escuro] {
        let tema = Tema::novo(&Marca::NEUTRA, modo);
        for fundo in [tema.fundo.painel, tema.fundo.recuo, tema.fundo.controle] {
            for texto in [tema.texto.forte, tema.texto.medio, tema.texto.fraco] {
                assert!(
                    texto.contraste(fundo) >= 4.5,
                    "{modo:?} {texto:?} em {fundo:?}"
                );
            }
        }
    }
}

#[test]
fn o_destaque_aparece_sobre_o_painel_nos_dois_modos() {
    for modo in [Modo::Claro, Modo::Escuro] {
        let tema = Tema::novo(&Marca::NEUTRA, modo);
        assert!(
            tema.acento.contraste(tema.fundo.painel) >= 3.0,
            "o destaque some no painel, no modo {modo:?}"
        );
        for fundo in [tema.acento, tema.acento_hover] {
            assert!(
                tema.sobre_acento.contraste(fundo) >= 4.5,
                "não dá para ler o que fica sobre o destaque, no modo {modo:?}"
            );
        }
    }
}
