const CELULA = 4;
const BATIDA = 1000 / 30;
const BAYER = [
  [0, 32, 8, 40, 2, 34, 10, 42],
  [48, 16, 56, 24, 50, 18, 58, 26],
  [12, 44, 4, 36, 14, 46, 6, 38],
  [60, 28, 52, 20, 62, 30, 54, 22],
  [3, 35, 11, 43, 1, 33, 9, 41],
  [51, 19, 59, 27, 49, 17, 57, 25],
  [15, 47, 7, 39, 13, 45, 5, 37],
  [63, 31, 55, 23, 61, 29, 53, 21],
];
const reduzido = matchMedia('(prefers-reduced-motion: reduce)');

const limiar = (coluna, linha) => (BAYER[linha & 7][coluna & 7] + 0.5) / 64;

function curva(x1, y1, x2, y2) {
  const em = (p, q, u) => 3 * p * u * (1 - u) ** 2 + 3 * q * u * u * (1 - u) + u ** 3;
  return tempo => {
    if (tempo <= 0) return 0;
    if (tempo >= 1) return 1;
    let [menor, maior] = [0, 1];
    for (let volta = 0; volta < 24; volta++) {
      const meio = (menor + maior) / 2;
      if (em(x1, x2, meio) < tempo) menor = meio;
      else maior = meio;
    }
    return em(y1, y2, menor);
  };
}

const CURVA_S = curva(0.5, 0, 0.35, 1);
const FREADA = curva(0.2, 0.7, 0.3, 1);

const DISTANCIAS = {
  esquerda: coluna => coluna,
  direita: (coluna, linha, grade) => grade.colunas - 1 - coluna,
  cima: (coluna, linha) => linha,
  baixo: (coluna, linha, grade) => grade.linhas - 1 - linha,
  canto: (coluna, linha) => coluna + linha,
};

function frente(origem, largura, andado, grade) {
  const distancia = DISTANCIAS[origem];
  const maior = Math.max(
    distancia(0, 0, grade),
    distancia(grade.colunas - 1, 0, grade),
    distancia(0, grade.linhas - 1, grade),
    distancia(grade.colunas - 1, grade.linhas - 1, grade),
  );
  const limite = andado * (maior + largura);
  return (coluna, linha) => distancia(coluna, linha, grade) + largura * limiar(coluna, linha) < limite;
}

function anel(ponto, largura, andado, grade) {
  const distancia = (coluna, linha) => Math.hypot(coluna + 0.5 - ponto.coluna, linha + 0.5 - ponto.linha);
  const maior = Math.max(
    distancia(0, 0),
    distancia(grade.colunas - 1, 0),
    distancia(0, grade.linhas - 1),
    distancia(grade.colunas - 1, grade.linhas - 1),
  );
  const alcance = andado * (maior + largura);
  return (coluna, linha) => {
    const dentro = (alcance - distancia(coluna, linha)) / largura;
    return limiar(coluna, linha) < 1.6 * (1 - Math.abs(2 * dentro - 1));
  };
}

function marchar(batidas, desenhar, acabar) {
  const inicio = performance.now();
  let feita = 0;
  let pedido = 0;
  const passo = agora => {
    const batida = Math.min(batidas, Math.floor((agora - inicio) / BATIDA) + 1);
    if (batida > feita) {
      feita = batida;
      desenhar(batida / batidas);
    }
    if (feita < batidas) pedido = requestAnimationFrame(passo);
    else acabar?.();
  };
  pedido = requestAnimationFrame(passo);
  return () => cancelAnimationFrame(pedido);
}

class Celulas {
  constructor(dono) {
    this.dono = dono;
    this.lugar = document.createElement('span');
    this.lugar.className = 'celulas';
    this.lugar.setAttribute('aria-hidden', 'true');
    this.tela = document.createElement('canvas');
    this.lugar.append(this.tela);
    dono.prepend(this.lugar);
    this.medir();
  }

  medir() {
    const { clientWidth: largura, clientHeight: altura } = this.lugar;
    this.arrumar(Math.ceil(largura / CELULA), Math.ceil(altura / CELULA));
    this.tela.style.width = `${this.grade.colunas * CELULA}px`;
    this.tela.style.height = `${this.grade.linhas * CELULA}px`;
  }

  arrumar(colunas, linhas) {
    this.grade = { colunas, linhas };
    this.tela.width = colunas;
    this.tela.height = linhas;
    this.pincel = this.tela.getContext('2d');
  }

  pintar(cor, acesa) {
    const { colunas, linhas } = this.grade;
    this.pincel.clearRect(0, 0, colunas, linhas);
    this.pincel.fillStyle = cor;
    for (let linha = 0; linha < linhas; linha++)
      for (let coluna = 0; coluna < colunas; coluna++)
        if (acesa(coluna, linha)) this.pincel.fillRect(coluna, linha, 1, 1);
  }

  sair() {
    this.lugar.remove();
  }
}

const cor = (dono, nome) => getComputedStyle(dono).getPropertyValue(nome).trim();

function lado_mais_perto(dono, evento) {
  const area = dono.getBoundingClientRect();
  const distancias = {
    esquerda: evento.clientX - area.left,
    direita: area.right - evento.clientX,
    cima: evento.clientY - area.top,
    baixo: area.bottom - evento.clientY,
  };
  return Object.keys(distancias).reduce((um, outro) => (distancias[outro] < distancias[um] ? outro : um));
}

const varreduras = new WeakMap();

function varrer(dono, dentro, evento) {
  const passagem = varreduras.get(dono);
  if (passagem) {
    passagem.sentido *= -1;
    return;
  }
  const lado = lado_mais_perto(dono, evento);
  const celulas = new Celulas(dono);
  const nova = { sentido: 1, tempo: 0, celulas };
  varreduras.set(dono, nova);
  dono.classList.remove('varrido');
  let ultima = performance.now() - BATIDA;
  const passo = agora => {
    if (agora - ultima >= BATIDA) {
      ultima = agora;
      nova.tempo += nova.sentido / 10;
      const passou = frente(lado, 8, FREADA(nova.tempo), celulas.grade);
      celulas.pintar(cor(dono, '--varre'), (coluna, linha) => passou(coluna, linha) === dentro);
    }
    const acabou = nova.sentido > 0 ? nova.tempo > 0.999 : nova.tempo < 0.001;
    if (!acabou) return requestAnimationFrame(passo);
    varreduras.delete(dono);
    dono.classList.toggle('varrido', (nova.tempo > 0.5) === dentro);
    celulas.sair();
  };
  requestAnimationFrame(passo);
}

function bicar(dono, evento) {
  const area = dono.getBoundingClientRect();
  const ponto = {
    coluna: (evento.clientX - area.left) / CELULA,
    linha: (evento.clientY - area.top) / CELULA,
  };
  const celulas = new Celulas(dono);
  marchar(
    14,
    tempo => celulas.pintar(cor(dono, '--bico') || cor(dono, '--borda-forte'), anel(ponto, 4, FREADA(tempo), celulas.grade)),
    () => celulas.sair(),
  );
}

function trecho(tempo, comeco, fim) {
  return Math.min(1, Math.max(0, (tempo - comeco) / (fim - comeco)));
}

function ecoar(dono) {
  const alcance = 6;
  const tela = document.createElement('canvas');
  const colunas = Math.ceil(dono.offsetWidth / CELULA) + 2 * alcance;
  const linhas = Math.ceil(dono.offsetHeight / CELULA) + 2 * alcance;
  tela.className = 'eco';
  tela.width = colunas;
  tela.height = linhas;
  tela.style.cssText = `width:${colunas * CELULA}px;height:${linhas * CELULA}px;left:${-alcance * CELULA}px;top:${-alcance * CELULA}px`;
  dono.append(tela);
  const pincel = tela.getContext('2d');
  marchar(
    25,
    tempo => {
      pincel.clearRect(0, 0, colunas, linhas);
      pincel.fillStyle = cor(document.documentElement, '--forte');
      for (const atraso of [0, 0.2]) {
        const parte = trecho(tempo, atraso, 0.8 + atraso);
        const onde = Math.ceil(FREADA(parte) * alcance);
        const perdidas = trecho(parte, 0.35, 1);
        for (let linha = 0; linha < linhas; linha++)
          for (let coluna = 0; coluna < colunas; coluna++) {
            const da_beira = Math.min(coluna, colunas - 1 - coluna, linha, linhas - 1 - linha);
            if (parte > 0 && alcance - da_beira === onde && limiar(coluna, linha) >= perdidas)
              pincel.fillRect(coluna, linha, 1, 1);
          }
      }
    },
    () => tela.remove(),
  );
}

function mascaras({ altura, sobe, largura, batidas, andar }) {
  const linhas = Math.ceil(altura / CELULA);
  const ponto = CELULA * devicePixelRatio;
  const faixa = largura + 2;
  const tela = document.createElement('canvas');
  tela.width = 8 * ponto;
  tela.height = faixa * ponto;
  const pincel = tela.getContext('2d');
  return Array.from({ length: batidas + 1 }, (_, batida) => {
    const limite = andar(batida / batidas) * (linhas + largura);
    const cheias = Math.max(0, Math.floor(limite - largura));
    const topo = sobe ? linhas - cheias - faixa : cheias;
    pincel.clearRect(0, 0, tela.width, tela.height);
    for (let linha = 0; linha < faixa; linha++)
      for (let coluna = 0; coluna < 8; coluna++) {
        const distancia = sobe ? linhas - 1 - topo - linha : topo + linha;
        if (distancia + largura * limiar(coluna, topo + linha) < limite)
          pincel.fillRect(coluna * ponto, linha * ponto, ponto, ponto);
      }
    return {
      maskImage: `url(${tela.toDataURL()}),linear-gradient(#000,#000)`,
      maskPosition: `0 ${topo * CELULA}px,0 ${sobe ? (topo + faixa) * CELULA : 0}px`,
      maskSize: `${8 * CELULA}px ${faixa * CELULA}px,100% ${cheias * CELULA}px`,
      maskRepeat: 'repeat-x,no-repeat',
      offset: batida / batidas,
      easing: 'steps(1,end)',
    };
  });
}

function desdobrar(folha, conteudo) {
  if (reduzido.matches) return;
  folha.animate(
    mascaras({ altura: folha.offsetHeight, sobe: false, largura: 8, batidas: 14, andar: FREADA }),
    { duration: 14 * BATIDA },
  );
  conteudo.slice(0, 8).forEach((linha, indice) =>
    linha.animate(
      [
        { opacity: 0, transform: 'translateY(4px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 200, delay: 67 * (indice + 1), fill: 'backwards', easing: 'cubic-bezier(.2,.7,.3,1)' },
    ),
  );
}

async function anoitecer(trocar, escurece) {
  if (!document.startViewTransition || reduzido.matches) return trocar();
  const troca = document.startViewTransition(trocar);
  const comecou = await troca.ready.then(() => true, () => false);
  if (!comecou) return;
  document.documentElement.animate(
    mascaras({ altura: innerHeight, sobe: escurece, largura: 16, batidas: 36, andar: CURVA_S }),
    { duration: 36 * BATIDA, fill: 'both', pseudoElement: '::view-transition-new(root)' },
  );
}

function chegar(foto, imagem) {
  if (reduzido.matches) return;
  const celulas = new Celulas(foto);
  const tom = cor(foto, '--controle');
  celulas.pintar(tom, () => true);
  const abrir = () => {
    celulas.medir();
    celulas.pintar(tom, () => true);
    marchar(
      25,
      tempo => {
        const passou = frente('canto', 8, FREADA(tempo), celulas.grade);
        celulas.pintar(tom, (coluna, linha) => !passou(coluna, linha));
      },
      () => celulas.sair(),
    );
  };
  imagem.addEventListener('load', abrir, { once: true });
  imagem.addEventListener('error', () => celulas.sair(), { once: true });
}

function abrir_a_marca(capa) {
  if (reduzido.matches) return;
  const celulas = new Celulas(capa);
  celulas.arrumar(98, 119);
  celulas.tela.style.cssText = '';
  celulas.pintar('#131313', () => true);
  marchar(
    64,
    tempo => {
      const passou = frente('cima', 8, CURVA_S(tempo), celulas.grade);
      celulas.pintar('#131313', (coluna, linha) => !passou(coluna, linha));
    },
    () => celulas.sair(),
  );
}
