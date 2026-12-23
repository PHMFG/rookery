use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::{RgbaImage, imageops};
use serde_json::Value;

use crate::malha::{Acabamento, Malha, Triangulo, Vertice};
use crate::matriz::{Matriz, unitario};

const CABECALHO: usize = 12;
const CABECALHO_DO_PEDACO: usize = 8;
const PEDACO_JSON: u32 = 0x4E4F_534A;
const PEDACO_BINARIO: u32 = 0x004E_4942;
const ANDARES: usize = 64;
const MAIS_TRIANGULOS: usize = 6_000_000;
const LADO_DA_TEXTURA: u32 = 1024;
const COMPACTACOES: [&str; 2] = ["KHR_draco_mesh_compression", "EXT_meshopt_compression"];
const EM_TIRA: u64 = 5;
const EM_LEQUE: u64 = 6;
const EM_TRIANGULOS: u64 = 4;

pub(crate) fn ler(caminho: &Path) -> Option<Malha> {
    let dados = std::fs::read(caminho).ok()?;
    let (texto, binario) = separar(&dados)?;
    let descricao: Value = serde_json::from_slice(texto).ok()?;
    let exigidas = descricao["extensionsRequired"].as_array();
    let compactada = exigidas.is_some_and(|nomes| {
        nomes
            .iter()
            .filter_map(Value::as_str)
            .any(|nome| COMPACTACOES.contains(&nome))
    });
    if compactada {
        return None;
    }
    Arquivo::novo(&descricao, binario)?.montar()
}

fn separar(dados: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    if !dados.starts_with(b"glTF") {
        return Some((dados, None));
    }
    let (mut texto, mut binario) = (None, None);
    let mut resto = dados.get(CABECALHO..)?;
    while resto.len() >= CABECALHO_DO_PEDACO {
        let (cabecalho, depois) = resto.split_at(CABECALHO_DO_PEDACO);
        let tamanho = usize::try_from(inteiro(cabecalho.get(..4)?)?).ok()?;
        let pedaco = depois.get(..tamanho)?;
        match inteiro(cabecalho.get(4..)?)? {
            PEDACO_JSON => texto = Some(pedaco),
            PEDACO_BINARIO => binario = Some(pedaco),
            _ => {}
        }
        resto = depois.get(tamanho..)?;
    }
    Some((texto?, binario))
}

fn inteiro(bytes: &[u8]) -> Option<u32> {
    bytes.try_into().ok().map(u32::from_le_bytes)
}

struct Arquivo<'a> {
    descricao: &'a Value,
    blocos: Vec<Vec<u8>>,
}

impl<'a> Arquivo<'a> {
    fn novo(descricao: &'a Value, binario: Option<&[u8]>) -> Option<Self> {
        let mut blocos = Vec::new();
        for bloco in descricao["buffers"].as_array()? {
            blocos.push(match bloco["uri"].as_str() {
                Some(endereco) => dentro_do_endereco(endereco)?,
                None => binario?.to_vec(),
            });
        }
        Some(Self { descricao, blocos })
    }

    fn montar(&self) -> Option<Malha> {
        let mut malha = Malha {
            vertices: Vec::new(),
            triangulos: Vec::new(),
            acabamentos: self.acabamentos(),
        };
        let cena = self.descricao["scene"].as_u64().unwrap_or(0);
        let raizes = &self.descricao["scenes"][usize::try_from(cena).ok()?]["nodes"];
        for raiz in raizes.as_array()? {
            self.visitar(raiz, Matriz::IDENTIDADE, 0, &mut malha)?;
        }
        (!malha.triangulos.is_empty()).then_some(malha)
    }

    fn visitar(
        &self,
        numero: &Value,
        de_cima: Matriz,
        andar: usize,
        malha: &mut Malha,
    ) -> Option<()> {
        if andar > ANDARES {
            return None;
        }
        let no = self.descricao["nodes"].get(indice(numero)?)?;
        let lugar = de_cima.vezes(lugar_do_no(no));
        if let Some(desenho) = no.get("mesh") {
            let com_ossos = no.get("skin").is_some();
            let lugar = if com_ossos { Matriz::IDENTIDADE } else { lugar };
            let partes = &self.descricao["meshes"][indice(desenho)?]["primitives"];
            for parte in partes.as_array()? {
                self.juntar(parte, lugar, malha)?;
            }
        }
        for filho in no["children"].as_array().into_iter().flatten() {
            self.visitar(filho, lugar, andar + 1, malha)?;
        }
        Some(())
    }

    fn juntar(&self, parte: &Value, lugar: Matriz, malha: &mut Malha) -> Option<()> {
        let campos = &parte["attributes"];
        let posicoes = self.numeros(campos.get("POSITION")?)?;
        let ler = |nome: &str| campos.get(nome).and_then(|campo| self.numeros(campo));
        let (normais, pontos, cores) = (ler("NORMAL"), ler("TEXCOORD_0"), ler("COLOR_0"));
        let primeiro = malha.vertices.len();
        for numero in 0..posicoes.linhas() {
            malha.vertices.push(Vertice {
                lugar: lugar.ponto(posicoes.colunas(numero)?),
                normal: normais
                    .as_ref()
                    .and_then(|normais| normais.colunas(numero))
                    .and_then(|normal| unitario(lugar.direcao(normal))),
                textura: pontos
                    .as_ref()
                    .and_then(|pontos| pontos.colunas(numero))
                    .unwrap_or_default(),
                cor: cores
                    .as_ref()
                    .and_then(|cores| cores.colunas(numero))
                    .unwrap_or([1.0; 3]),
            });
        }
        let ordem = match parte.get("indices") {
            Some(indices) => self.indices(indices)?,
            None => (0..posicoes.linhas()).collect(),
        };
        let modo = parte["mode"].as_u64().unwrap_or(EM_TRIANGULOS);
        let acabamento = parte.get("material").and_then(indice);
        for cantos in tres_a_tres(&ordem, modo) {
            if malha.triangulos.len() >= MAIS_TRIANGULOS
                || cantos.iter().any(|canto| *canto >= posicoes.linhas())
            {
                return None;
            }
            malha.triangulos.push(Triangulo {
                cantos: cantos.map(|canto| primeiro + canto),
                acabamento,
            });
        }
        Some(())
    }

    fn acabamentos(&self) -> Vec<Acabamento> {
        let texturas: Vec<Option<RgbaImage>> = self.descricao["textures"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|textura| self.textura(textura))
            .collect();
        self.descricao["materials"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|material| {
                let base = &material["pbrMetallicRoughness"];
                let fator = base["baseColorFactor"].as_array();
                let canal = |canal: usize| {
                    fator
                        .and_then(|fator| fator.get(canal)?.as_f64())
                        .map_or(1.0, |valor| valor as f32)
                };
                Acabamento {
                    cor: [0, 1, 2, 3].map(canal),
                    textura: indice(&base["baseColorTexture"]["index"])
                        .and_then(|numero| texturas.get(numero)?.clone()),
                }
            })
            .collect()
    }

    fn textura(&self, textura: &Value) -> Option<RgbaImage> {
        let outra = &textura["extensions"]["EXT_texture_webp"]["source"];
        let numero = indice(outra).or_else(|| indice(&textura["source"]))?;
        let imagem = &self.descricao["images"][numero];
        let dados = match imagem["uri"].as_str() {
            Some(endereco) => dentro_do_endereco(endereco)?,
            None => self.trecho(&imagem["bufferView"])?.to_vec(),
        };
        let imagem = image::load_from_memory(&dados).ok()?;
        let grande = imagem.width().max(imagem.height()) > LADO_DA_TEXTURA;
        Some(if grande {
            let filtro = imageops::FilterType::Triangle;
            imagem
                .resize(LADO_DA_TEXTURA, LADO_DA_TEXTURA, filtro)
                .into_rgba8()
        } else {
            imagem.into_rgba8()
        })
    }

    fn trecho(&self, vista: &Value) -> Option<&[u8]> {
        let vista = self.descricao["bufferViews"].get(indice(vista)?)?;
        let bloco = self.blocos.get(indice(&vista["buffer"])?)?;
        let inicio = tamanho(&vista["byteOffset"]);
        bloco.get(inicio..inicio.checked_add(tamanho(&vista["byteLength"]))?)
    }

    fn numeros(&self, campo: &Value) -> Option<Numeros> {
        let campo = self.descricao["accessors"].get(indice(campo)?)?;
        let colunas = match campo["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let forma = Forma::do_codigo(campo["componentType"].as_u64()?)?;
        let linhas = tamanho(&campo["count"]);
        let largura = colunas * forma.bytes();
        let vista = &self.descricao["bufferViews"][indice(&campo["bufferView"])?];
        let passo = match tamanho(&vista["byteStride"]) {
            0 => largura,
            passo => passo,
        };
        let trecho = self
            .trecho(&campo["bufferView"])?
            .get(tamanho(&campo["byteOffset"])..)?;
        let fim = linhas.checked_sub(1)?.checked_mul(passo)?;
        if trecho.len() < fim.checked_add(largura)? {
            return None;
        }
        let normalizado = campo["normalized"].as_bool().unwrap_or(false);
        let valores = (0..linhas)
            .flat_map(|linha| {
                trecho[linha * passo..][..largura]
                    .chunks_exact(forma.bytes())
                    .map(|bytes| forma.ler(bytes, normalizado))
            })
            .collect();
        Some(Numeros { valores, colunas })
    }

    fn indices(&self, campo: &Value) -> Option<Vec<usize>> {
        let numeros = self.numeros(campo)?;
        Some(
            numeros
                .valores
                .into_iter()
                .map(|valor| valor as usize)
                .collect(),
        )
    }
}

struct Numeros {
    valores: Vec<f64>,
    colunas: usize,
}

impl Numeros {
    fn linhas(&self) -> usize {
        self.valores.len() / self.colunas
    }

    fn colunas<const N: usize>(&self, numero: usize) -> Option<[f32; N]> {
        let inicio = numero.checked_mul(self.colunas)?;
        let linha = self.valores.get(inicio..inicio + self.colunas)?;
        let linha: &[f64; N] = linha.first_chunk()?;
        Some(linha.map(|valor| valor as f32))
    }
}

#[derive(Clone, Copy)]
enum Forma {
    ByteComSinal,
    Byte,
    CurtoComSinal,
    Curto,
    Inteiro,
    Real,
}

impl Forma {
    const fn do_codigo(codigo: u64) -> Option<Self> {
        match codigo {
            5120 => Some(Self::ByteComSinal),
            5121 => Some(Self::Byte),
            5122 => Some(Self::CurtoComSinal),
            5123 => Some(Self::Curto),
            5125 => Some(Self::Inteiro),
            5126 => Some(Self::Real),
            _ => None,
        }
    }

    const fn bytes(self) -> usize {
        match self {
            Self::ByteComSinal | Self::Byte => 1,
            Self::CurtoComSinal | Self::Curto => 2,
            Self::Inteiro | Self::Real => 4,
        }
    }

    fn ler(self, bytes: &[u8], normalizado: bool) -> f64 {
        let quatro = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 4]);
        let dois = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 2]);
        let primeiro = bytes.first().copied().unwrap_or(0);
        let (valor, maior) = match self {
            Self::ByteComSinal => (f64::from(primeiro.cast_signed()), f64::from(i8::MAX)),
            Self::Byte => (f64::from(primeiro), f64::from(u8::MAX)),
            Self::CurtoComSinal => (
                f64::from(i16::from_le_bytes(dois(bytes))),
                f64::from(i16::MAX),
            ),
            Self::Curto => (
                f64::from(u16::from_le_bytes(dois(bytes))),
                f64::from(u16::MAX),
            ),
            Self::Inteiro => (f64::from(u32::from_le_bytes(quatro(bytes))), 1.0),
            Self::Real => (f64::from(f32::from_le_bytes(quatro(bytes))), 1.0),
        };
        if normalizado {
            (valor / maior).max(-1.0)
        } else {
            valor
        }
    }
}

fn tres_a_tres(ordem: &[usize], modo: u64) -> Vec<[usize; 3]> {
    match modo {
        EM_TRIANGULOS => ordem.as_chunks::<3>().0.to_vec(),
        EM_TIRA => ordem
            .array_windows::<3>()
            .enumerate()
            .map(|(numero, [a, b, c])| {
                if numero % 2 == 0 {
                    [*a, *b, *c]
                } else {
                    [*b, *a, *c]
                }
            })
            .collect(),
        EM_LEQUE => ordem
            .array_windows::<2>()
            .skip(1)
            .map(|[b, c]| [ordem[0], *b, *c])
            .collect(),
        _ => Vec::new(),
    }
}

fn lugar_do_no(no: &Value) -> Matriz {
    let lista = |nome: &str, padrao: &[f32]| -> Vec<f32> {
        no[nome]
            .as_array()
            .map(|valores| {
                valores
                    .iter()
                    .map(|valor| valor.as_f64().unwrap_or(0.0) as f32)
                    .collect()
            })
            .filter(|valores: &Vec<f32>| valores.len() == padrao.len())
            .unwrap_or_else(|| padrao.to_vec())
    };
    if no.get("matrix").is_some() {
        return Matriz::em_colunas(&lista("matrix", &[0.0; 16]));
    }
    Matriz::montar(
        &lista("translation", &[0.0; 3]),
        &lista("rotation", &[0.0, 0.0, 0.0, 1.0]),
        &lista("scale", &[1.0; 3]),
    )
}

fn indice(valor: &Value) -> Option<usize> {
    usize::try_from(valor.as_u64()?).ok()
}

fn tamanho(valor: &Value) -> usize {
    indice(valor).unwrap_or(0)
}

fn dentro_do_endereco(endereco: &str) -> Option<Vec<u8>> {
    let (_, dados) = endereco.strip_prefix("data:")?.split_once(";base64,")?;
    BASE64_STANDARD.decode(dados).ok()
}
