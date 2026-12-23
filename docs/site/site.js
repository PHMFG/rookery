const raiz = document.documentElement;
const um = seletor => document.querySelector(seletor);
const todos = seletor => [...document.querySelectorAll(seletor)];
const icone = nome => `<svg class="i" aria-hidden="true"><use href="#icone-${nome}"/></svg>`;

const lembrar = (chave, valor) => {
  try {
    localStorage.setItem(chave, valor);
  } catch {
    return;
  }
};
const lembrado = chave => {
  try {
    return localStorage.getItem(chave);
  } catch {
    return null;
  }
};

const seguir_o_movimento = () => raiz.classList.toggle('vivo', !reduzido.matches);
reduzido.addEventListener('change', seguir_o_movimento);
seguir_o_movimento();

function preparar_codigos() {
  todos('.pagina pre').forEach(pre => {
    const codigo = document.createElement('div');
    codigo.className = 'codigo';
    pre.replaceWith(codigo);
    codigo.append(pre);
    const botao = document.createElement('button');
    botao.type = 'button';
    botao.className = 'icone varre copiar';
    botao.dataset.dica = 'Copiar';
    botao.setAttribute('aria-label', 'Copiar o código');
    botao.innerHTML = icone('copiar');
    botao.addEventListener('click', evento => copiar(botao, pre.textContent.trimEnd() + '\n', evento));
    codigo.append(botao);
    const lingua = pre.querySelector('code[class*=language-]');
    if (lingua && window.hljs && /language-(rust|toml|json|bash)/.test(lingua.className))
      (hljs.highlightElement || hljs.highlightBlock)(lingua);
  });
}

function preparar_respostas() {
  todos('.varre').forEach(dono => {
    dono.addEventListener('pointerenter', evento => {
      if (evento.pointerType === 'mouse' && !reduzido.matches) varrer(dono, true, evento);
    });
    dono.addEventListener('pointerleave', evento => {
      if (evento.pointerType === 'mouse' && !reduzido.matches) varrer(dono, false, evento);
    });
  });
  addEventListener('pointerdown', evento => {
    const dono = evento.target.closest('.botao, .icone, .item, .achado');
    if (dono && evento.button === 0 && !reduzido.matches) bicar(dono, evento);
  });
}

let dica = null;
let dica_marcada = 0;
let dica_fechou = -Infinity;

function mostrar_dica(dono, texto) {
  esconder_dica();
  dica = document.createElement('span');
  dica.className = 'dica';
  dica.setAttribute('aria-hidden', 'true');
  const escrito = document.createElement('span');
  escrito.textContent = texto;
  escrito.style.display = 'inline-block';
  dica.append(escrito);
  document.body.append(dica);
  const area = dono.getBoundingClientRect();
  const largura = dica.offsetWidth;
  const esquerda = Math.min(innerWidth - largura - 8, Math.max(8, area.left + (area.width - largura) / 2));
  const embaixo = area.bottom + 4 + dica.offsetHeight < innerHeight;
  dica.style.left = `${esquerda}px`;
  dica.style.top = `${embaixo ? area.bottom + 4 : area.top - 4 - dica.offsetHeight}px`;
  desdobrar(dica, [escrito]);
}

function esconder_dica() {
  clearTimeout(dica_marcada);
  if (!dica) return;
  dica.remove();
  dica = null;
  dica_fechou = performance.now();
}

function preparar_dicas() {
  const marcar = dono => {
    clearTimeout(dica_marcada);
    const espera = performance.now() - dica_fechou < 300 ? 0 : 500;
    dica_marcada = setTimeout(() => mostrar_dica(dono, dono.dataset.dica), espera);
  };
  todos('[data-dica]').forEach(dono => {
    dono.addEventListener('pointerenter', evento => evento.pointerType === 'mouse' && marcar(dono));
    dono.addEventListener('pointerleave', esconder_dica);
    dono.addEventListener('focus', () => dono.matches(':focus-visible') && marcar(dono));
    dono.addEventListener('blur', esconder_dica);
    dono.addEventListener('pointerdown', esconder_dica);
  });
  um('.rolagem').addEventListener('scroll', esconder_dica, { passive: true });
}

async function escrever_na_area(texto) {
  try {
    await navigator.clipboard.writeText(texto);
  } catch {
    const caixa = document.createElement('textarea');
    caixa.value = texto;
    caixa.style.cssText = 'position:fixed;opacity:0';
    document.body.append(caixa);
    caixa.select();
    document.execCommand('copy');
    caixa.remove();
  }
}

const copias = new WeakMap();

async function copiar(botao, texto) {
  const foco = document.activeElement;
  await escrever_na_area(texto);
  foco?.focus?.({ preventScroll: true });
  const desenho = botao.querySelector('use');
  const rotulo = botao.querySelector('span:not(.celulas)');
  const antes = copias.get(botao) || { rotulo: rotulo?.textContent };
  clearTimeout(antes.volta);
  desenho.setAttribute('href', '#icone-certo');
  if (rotulo) rotulo.textContent = 'Copiado';
  else mostrar_dica(botao, 'Copiado');
  um('.falado').textContent = 'Copiado';
  if (!reduzido.matches) ecoar(botao);
  antes.volta = setTimeout(() => {
    desenho.setAttribute('href', '#icone-copiar');
    if (rotulo) rotulo.textContent = antes.rotulo;
    else esconder_dica();
    um('.falado').textContent = '';
    copias.delete(botao);
  }, 2000);
  copias.set(botao, antes);
}

const espera = tempo => new Promise(pronto => setTimeout(pronto, tempo));

async function trocar_tema() {
  const novo = raiz.dataset.tema === 'claro' ? 'escuro' : 'claro';
  const na_tela = todos(`.foto .no-${novo}, .palco .no-${novo}`).filter(imagem => {
    const area = imagem.parentElement.getBoundingClientRect();
    return area.bottom > 0 && area.top < innerHeight;
  });
  na_tela.forEach(imagem => (imagem.loading = 'eager'));
  await Promise.race([Promise.allSettled(na_tela.map(imagem => imagem.decode())), espera(300)]);
  esconder_dica();
  await anoitecer(() => (raiz.dataset.tema = novo), novo === 'escuro');
  lembrar('tema', novo);
}

function preparar_tema() {
  um('#tema').addEventListener('click', trocar_tema);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', evento => {
    if (!lembrado('tema')) raiz.dataset.tema = evento.matches ? 'escuro' : 'claro';
  });
}

function preparar_imagens() {
  const vigia = new IntersectionObserver(vistas => {
    vistas
      .filter(vista => vista.isIntersecting)
      .forEach(({ target }) => {
        vigia.unobserve(target);
        const imagem = target.querySelector(`img.no-${raiz.dataset.tema}`);
        if (imagem && !imagem.complete) chegar(target, imagem);
      });
  });
  todos('.foto:not(.capa)').forEach(foto => vigia.observe(foto));
  const capa = um('.capa');
  if (capa && !lembrado('abriu')) {
    lembrar('abriu', 'sim');
    abrir_a_marca(capa);
  }
}

function tocar(movimento) {
  const imagem = movimento.querySelector(`img.no-${raiz.dataset.tema}`);
  const vez = Number(movimento.dataset.vez || 0) + 1;
  movimento.dataset.vez = vez;
  const nova = new Image();
  nova.src = `${imagem.dataset.filme}?${vez}`;
  nova.addEventListener('load', () => (imagem.src = nova.src), { once: true });
}

function preparar_movimentos() {
  const vigia = new IntersectionObserver(
    vistas =>
      vistas
        .filter(vista => vista.isIntersecting)
        .forEach(({ target }) => {
          vigia.unobserve(target);
          if (!reduzido.matches) tocar(target);
        }),
    { threshold: 0.9 },
  );
  todos('.movimento').forEach(movimento => {
    movimento.querySelector('.botao').addEventListener('click', () => tocar(movimento));
    vigia.observe(movimento);
  });
}

function preparar_nesta_pagina() {
  const partes = todos('.pagina h2[id]');
  if (partes.length < 2) return;
  const nesta = um('.nesta');
  const titulo = document.createElement('h2');
  titulo.textContent = 'Nesta página';
  nesta.hidden = false;
  nesta.append(titulo);
  const ligacoes = partes.map(parte => {
    const ligacao = document.createElement('a');
    ligacao.className = 'varre';
    ligacao.href = `#${parte.id}`;
    ligacao.textContent = parte.textContent;
    nesta.append(ligacao);
    return ligacao;
  });
  const rolagem = um('.rolagem');
  const marcar = () => {
    const no_fim = rolagem.scrollTop + rolagem.clientHeight >= rolagem.scrollHeight - 2;
    const topo = rolagem.getBoundingClientRect().top + 24;
    const passadas = partes.filter(parte => parte.getBoundingClientRect().top <= topo).length;
    const atual = no_fim && rolagem.scrollTop > 0 ? partes.length - 1 : Math.max(0, passadas - 1);
    ligacoes.forEach((ligacao, indice) =>
      indice === atual ? ligacao.setAttribute('aria-current', 'true') : ligacao.removeAttribute('aria-current'),
    );
  };
  rolagem.addEventListener('scroll', marcar, { passive: true });
  marcar();
}

function preparar_menu() {
  const botao = um('.abre-menu');
  const abrir = aberto => {
    if (aberto) raiz.dataset.menu = 'aberto';
    else delete raiz.dataset.menu;
    botao.setAttribute('aria-expanded', String(aberto));
  };
  botao.addEventListener('click', () => {
    abrir(true);
    um('.barra a').focus({ preventScroll: true, focusVisible: false });
  });
  um('.veu').addEventListener('click', () => abrir(false));
  addEventListener('keydown', evento => {
    if (evento.key === 'Escape' && raiz.dataset.menu) {
      abrir(false);
      botao.focus();
    }
  });
}

const liso = texto => texto.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const seguro = texto => texto.replace(/[&<>"]/g, letra => `&#${letra.charCodeAt(0)};`);
const PARTE = /[\p{L}\p{N}_]+/gu;

let indice = null;

function abrir_indice() {
  indice ||= new Promise((pronto, falhou) => {
    const codigo = document.createElement('script');
    codigo.src = INDICE;
    codigo.addEventListener('load', () => pronto(ler_indice()));
    codigo.addEventListener('error', falhou);
    document.head.append(codigo);
  });
  return indice;
}

function ler_indice() {
  const { doc_urls, index } = window.search;
  return doc_urls.map((endereco, numero) => {
    const { title, body, breadcrumbs } = index.documentStore.docs[numero];
    const texto = body.replace(/\s+/g, ' ');
    return {
      endereco: RAIZ + endereco,
      titulo: title,
      pagina: breadcrumbs.split(' » ')[0],
      de_nomes: endereco.startsWith('referencia/'),
      texto,
      titulo_liso: liso(title),
      texto_liso: liso(texto),
    };
  });
}

function pontos(parte, palavras) {
  let soma = parte.de_nomes ? 0 : 4;
  for (const palavra of palavras) {
    const no_titulo = parte.titulo_liso.indexOf(palavra);
    const no_texto = parte.texto_liso.indexOf(palavra);
    if (no_titulo < 0 && no_texto < 0) return 0;
    if (no_titulo === 0) soma += 20;
    else if (no_titulo > 0) soma += 12;
    if (no_texto >= 0) soma += 1 + Math.min(4, parte.texto_liso.split(palavra).length - 1);
  }
  return soma;
}

function amostra(parte, palavras) {
  const onde = Math.max(0, parte.texto_liso.indexOf(palavras.find(palavra => parte.texto_liso.includes(palavra))));
  const mesmo_tamanho = parte.texto.length === parte.texto_liso.length;
  const comeco = mesmo_tamanho && onde > 32 ? parte.texto.indexOf(' ', onde - 32) + 1 : 0;
  const pedaco = parte.texto.slice(comeco, comeco + 110);
  const marcado = pedaco.replace(PARTE, palavra =>
    palavras.some(procurada => liso(palavra).includes(procurada)) ? `\u0001${palavra}\u0002` : palavra,
  );
  return (comeco ? '… ' : '') + seguro(marcado).replaceAll('\u0001', '<mark>').replaceAll('\u0002', '</mark>');
}

function preparar_busca() {
  const campo = um('.busca input');
  const lugar = um('.achados');
  const folha = um('.folha');
  let escolhido = 0;
  let pedido = 0;

  const linhas = () => [...folha.querySelectorAll('.achado')];
  const fechar = () => {
    lugar.hidden = true;
    campo.setAttribute('aria-expanded', 'false');
    campo.removeAttribute('aria-activedescendant');
  };
  const escolher = novo => {
    const todas = linhas();
    if (!todas.length) return;
    escolhido = (novo + todas.length) % todas.length;
    todas.forEach((linha, numero) => {
      linha.classList.toggle('escolhido', numero === escolhido);
      linha.setAttribute('aria-selected', String(numero === escolhido));
    });
    campo.setAttribute('aria-activedescendant', todas[escolhido].id);
    todas[escolhido].scrollIntoView({ block: 'nearest' });
  };
  const mostrar = html => {
    const abria = lugar.hidden;
    folha.innerHTML = html;
    lugar.hidden = false;
    campo.setAttribute('aria-expanded', 'true');
    if (abria) desdobrar(folha, [...folha.children]);
  };
  const procurar = async () => {
    const palavras = liso(campo.value).split(/\s+/).filter(Boolean);
    const este = ++pedido;
    if (!palavras.length) return fechar();
    const partes = await abrir_indice().catch(() => null);
    if (este !== pedido) return;
    if (!partes) return mostrar('<p class="nada">A busca não abriu. Recarregue a página.</p>');
    const achados = partes
      .map(parte => ({ parte, soma: pontos(parte, palavras) }))
      .filter(({ soma }) => soma > 0)
      .sort((antes, depois) => depois.soma - antes.soma)
      .slice(0, 8);
    if (!achados.length) return mostrar('<p class="nada">Nada com essas palavras. Tente uma só.</p>');
    mostrar(
      achados
        .map(({ parte }, numero) => {
          const pagina = liso(parte.pagina) === parte.titulo_liso ? '' : `<small>${seguro(parte.pagina)}</small>`;
          return `<a class="achado" role="option" id="achado-${numero}" tabindex="-1" href="${seguro(parte.endereco)}"><b>${seguro(parte.titulo)}${pagina}</b><span>${amostra(parte, palavras)}</span></a>`;
        })
        .join(''),
    );
    escolher(0);
  };

  campo.addEventListener('focus', () => abrir_indice().catch(() => null));
  campo.addEventListener('input', procurar);
  campo.addEventListener('keydown', evento => {
    if (evento.key === 'Escape') {
      evento.stopPropagation();
      if (lugar.hidden) campo.blur();
      campo.value = '';
      fechar();
    } else if (evento.key === 'Enter' && !lugar.hidden) {
      linhas()[escolhido]?.click();
    } else if (evento.key === 'ArrowDown' || evento.key === 'ArrowUp') {
      evento.preventDefault();
      escolher(escolhido + (evento.key === 'ArrowDown' ? 1 : -1));
    }
  });
  folha.addEventListener('pointermove', evento => {
    const linha = evento.target.closest('.achado');
    if (linha) {
      const numero = linhas().indexOf(linha);
      if (numero !== escolhido) escolher(numero);
    }
  });
  folha.addEventListener('click', () => {
    campo.blur();
    setTimeout(fechar);
  });
  addEventListener('pointerdown', evento => {
    if (!evento.target.closest('.achados, .busca')) fechar();
  });
  addEventListener('keydown', evento => {
    const escrevendo = evento.target.closest('input, textarea');
    if (evento.key === '/' && !escrevendo && !evento.metaKey && !evento.ctrlKey) {
      evento.preventDefault();
      campo.focus();
      campo.select();
    }
  });
}

preparar_codigos();
preparar_nesta_pagina();
preparar_respostas();
preparar_dicas();
preparar_tema();
preparar_imagens();
preparar_movimentos();
preparar_menu();
preparar_busca();

const botao_da_skill = um('#copiar-skill');
botao_da_skill?.addEventListener('click', () => copiar(botao_da_skill, um('#texto-da-skill').textContent.trimStart()));
