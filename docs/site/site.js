const root = document.documentElement;
const one = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
const icon = name => `<svg class="i" aria-hidden="true"><use href="#icon-${name}"/></svg>`;

const remember = (key, value) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    return;
  }
};
const remembered = key => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

const follow_motion_setting = () => root.classList.toggle('live', !reduced_motion.matches);
reduced_motion.addEventListener('change', follow_motion_setting);
follow_motion_setting();

function set_up_code() {
  all('.page pre').forEach(pre => {
    const code = document.createElement('div');
    code.className = 'code';
    pre.replaceWith(code);
    code.append(pre);
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'icon sweep copy';
    button.dataset.tooltip = 'Copy';
    button.setAttribute('aria-label', 'Copy code');
    button.innerHTML = icon('copiar');
    button.addEventListener('click', event => copy(button, pre.textContent.trimEnd() + '\n', event));
    code.append(button);
    const language = pre.querySelector('code[class*=language-]');
    if (language && window.hljs && /language-(rust|toml|json|bash)/.test(language.className))
      (hljs.highlightElement || hljs.highlightBlock)(language);
  });
}

function set_up_feedback() {
  all('.sweep').forEach(owner => {
    owner.addEventListener('pointerenter', event => {
      if (event.pointerType === 'mouse' && !reduced_motion.matches) sweep(owner, true, event);
    });
    owner.addEventListener('pointerleave', event => {
      if (event.pointerType === 'mouse' && !reduced_motion.matches) sweep(owner, false, event);
    });
  });
  addEventListener('pointerdown', event => {
    const owner = event.target.closest('.button, .icon, .item, .result');
    if (owner && event.button === 0 && !reduced_motion.matches) peck(owner, event);
  });
}

let tooltip = null;
let tooltip_timer = 0;
let tooltip_closed = -Infinity;

function show_tooltip(owner, text) {
  hide_tooltip();
  tooltip = document.createElement('span');
  tooltip.className = 'tooltip';
  tooltip.setAttribute('aria-hidden', 'true');
  const label = document.createElement('span');
  label.textContent = text;
  label.style.display = 'inline-block';
  tooltip.append(label);
  document.body.append(tooltip);
  const area = owner.getBoundingClientRect();
  const width = tooltip.offsetWidth;
  const left = Math.min(innerWidth - width - 8, Math.max(8, area.left + (area.width - width) / 2));
  const below = area.bottom + 4 + tooltip.offsetHeight < innerHeight;
  tooltip.style.left = `${left}px`;
  tooltip.style.top = `${below ? area.bottom + 4 : area.top - 4 - tooltip.offsetHeight}px`;
  unfold(tooltip, [label]);
}

function hide_tooltip() {
  clearTimeout(tooltip_timer);
  if (!tooltip) return;
  tooltip.remove();
  tooltip = null;
  tooltip_closed = performance.now();
}

function set_up_tooltips() {
  const mark = owner => {
    clearTimeout(tooltip_timer);
    const pause = performance.now() - tooltip_closed < 300 ? 0 : 500;
    tooltip_timer = setTimeout(() => show_tooltip(owner, owner.dataset.tooltip), pause);
  };
  all('[data-tooltip]').forEach(owner => {
    owner.addEventListener('pointerenter', event => event.pointerType === 'mouse' && mark(owner));
    owner.addEventListener('pointerleave', hide_tooltip);
    owner.addEventListener('focus', () => owner.matches(':focus-visible') && mark(owner));
    owner.addEventListener('blur', hide_tooltip);
    owner.addEventListener('pointerdown', hide_tooltip);
  });
  one('.scroller').addEventListener('scroll', hide_tooltip, { passive: true });
}

async function write_clipboard(text) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const box = document.createElement('textarea');
    box.value = text;
    box.style.cssText = 'position:fixed;opacity:0';
    document.body.append(box);
    box.select();
    document.execCommand('copy');
    box.remove();
  }
}

const copies = new WeakMap();

async function copy(button, text) {
  const focused = document.activeElement;
  await write_clipboard(text);
  focused?.focus?.({ preventScroll: true });
  const drawing = button.querySelector('use');
  const caption = button.querySelector('span:not(.cells)');
  const previous = copies.get(button) || { caption: caption?.textContent };
  clearTimeout(previous.turn);
  drawing.setAttribute('href', '#icon-certo');
  if (caption) caption.textContent = 'Copied';
  else show_tooltip(button, 'Copied');
  one('.announcer').textContent = 'Copied';
  if (!reduced_motion.matches) echo(button);
  previous.turn = setTimeout(() => {
    drawing.setAttribute('href', '#icon-copiar');
    if (caption) caption.textContent = previous.caption;
    else hide_tooltip();
    one('.announcer').textContent = '';
    copies.delete(button);
  }, 2000);
  copies.set(button, previous);
}

const pause = time => new Promise(done => setTimeout(done, time));

async function switch_theme() {
  const next = root.dataset.theme === 'light' ? 'dark' : 'light';
  const on_screen = all(`.photo .in-${next}, .stage .in-${next}`).filter(image => {
    const area = image.parentElement.getBoundingClientRect();
    return area.bottom > 0 && area.top < innerHeight;
  });
  on_screen.forEach(image => (image.loading = 'eager'));
  await Promise.race([Promise.allSettled(on_screen.map(image => image.decode())), pause(300)]);
  hide_tooltip();
  remember('theme', next);
  nightfall(() => (root.dataset.theme = next), next === 'dark');
}

function set_up_theme() {
  one('#theme-toggle').addEventListener('click', switch_theme);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', event => {
    if (!remembered('theme')) root.dataset.theme = event.matches ? 'dark' : 'light';
  });
}

function set_up_images() {
  const observer = new IntersectionObserver(entries => {
    entries
      .filter(entry => entry.isIntersecting)
      .forEach(({ target }) => {
        observer.unobserve(target);
        const image = target.querySelector(`img.in-${root.dataset.theme}`);
        if (image && !image.complete) arrive(target, image);
      });
  });
  all('.photo:not(.cover)').forEach(photo => observer.observe(photo));
  const cover = one('.cover');
  if (cover && !remembered('opened')) {
    remember('opened', 'yes');
    reveal_brand(cover);
  }
}

function play(motion) {
  const image = motion.querySelector(`img.in-${root.dataset.theme}`);
  const count = Number(motion.dataset.count || 0) + 1;
  motion.dataset.count = count;
  const fresh = new Image();
  fresh.src = `${image.dataset.animation}?${count}`;
  fresh.addEventListener('load', () => (image.src = fresh.src), { once: true });
}

function set_up_motions() {
  const observer = new IntersectionObserver(
    entries =>
      entries
        .filter(entry => entry.isIntersecting)
        .forEach(({ target }) => {
          observer.unobserve(target);
          if (!reduced_motion.matches) play(target);
        }),
    { threshold: 0.9 },
  );
  all('.motion').forEach(motion => {
    motion.querySelector('.button').addEventListener('click', () => play(motion));
    observer.observe(motion);
  });
}

function set_up_on_this_page() {
  const sections = all('.page h2[id]');
  if (sections.length < 2) return;
  const aside = one('.on-this-page');
  const title = document.createElement('h2');
  title.textContent = 'On this page';
  aside.hidden = false;
  aside.append(title);
  const links = sections.map(section => {
    const link = document.createElement('a');
    link.className = 'sweep';
    link.href = `#${section.id}`;
    link.textContent = section.textContent;
    aside.append(link);
    return link;
  });
  const scroller = one('.scroller');
  const mark = () => {
    const at_end = scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2;
    const top_edge = scroller.getBoundingClientRect().top + 24;
    const above = sections.filter(section => section.getBoundingClientRect().top <= top_edge).length;
    const current = at_end && scroller.scrollTop > 0 ? sections.length - 1 : Math.max(0, above - 1);
    links.forEach((link, position) =>
      position === current ? link.setAttribute('aria-current', 'true') : link.removeAttribute('aria-current'),
    );
  };
  scroller.addEventListener('scroll', mark, { passive: true });
  mark();
}

function set_up_menu() {
  const button = one('.open-menu');
  const open = is_open => {
    if (is_open) root.dataset.menu = 'open';
    else delete root.dataset.menu;
    button.setAttribute('aria-expanded', String(is_open));
  };
  button.addEventListener('click', () => {
    open(true);
    one('.sidebar a').focus({ preventScroll: true, focusVisible: false });
  });
  one('.veil').addEventListener('click', () => open(false));
  addEventListener('keydown', event => {
    if (event.key === 'Escape' && root.dataset.menu) {
      open(false);
      button.focus();
    }
  });
}

const plain = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const escape_html = text => text.replace(/[&<>"]/g, letter => `&#${letter.charCodeAt(0)};`);
const WORD = /[\p{L}\p{N}_]+/gu;

let search_index = null;

function open_index() {
  search_index ||= new Promise((done, failed) => {
    const code = document.createElement('script');
    code.src = SEARCH_INDEX;
    code.addEventListener('load', () => done(read_index()));
    code.addEventListener('error', failed);
    document.head.append(code);
  });
  return search_index;
}

function read_index() {
  const { doc_urls, index } = window.search;
  return doc_urls.map((address, number) => {
    const { title, body, breadcrumbs } = index.documentStore.docs[number];
    const text = body.replace(/\s+/g, ' ');
    return {
      address: ROOT_PATH + address,
      title,
      page: breadcrumbs.split(' » ')[0],
      is_reference: address.startsWith('reference/'),
      text,
      title_plain: plain(title),
      text_plain: plain(text),
    };
  });
}

function score_of(section, words) {
  let score = section.is_reference ? 0 : 4;
  for (const word of words) {
    const in_title = section.title_plain.indexOf(word);
    const in_text = section.text_plain.indexOf(word);
    if (in_title < 0 && in_text < 0) return 0;
    if (in_title === 0) score += 20;
    else if (in_title > 0) score += 12;
    if (in_text >= 0) score += 1 + Math.min(4, section.text_plain.split(word).length - 1);
  }
  return score;
}

function excerpt(section, words) {
  const at = Math.max(0, section.text_plain.indexOf(words.find(word => section.text_plain.includes(word))));
  const same_length = section.text.length === section.text_plain.length;
  const start = same_length && at > 32 ? section.text.indexOf(' ', at - 32) + 1 : 0;
  const piece = section.text.slice(start, start + 110);
  const marked = piece.replace(WORD, word =>
    words.some(searched => plain(word).includes(searched)) ? `\u0001${word}\u0002` : word,
  );
  return (start ? '… ' : '') + escape_html(marked).replaceAll('\u0001', '<mark>').replaceAll('\u0002', '</mark>');
}

function set_up_search() {
  const field = one('.search input');
  const host = one('.results');
  const sheet = one('.sheet');
  let selected = 0;
  let request = 0;

  const rows = () => [...sheet.querySelectorAll('.result')];
  const close = () => {
    host.hidden = true;
    field.setAttribute('aria-expanded', 'false');
    field.removeAttribute('aria-activedescendant');
  };
  const select = next => {
    const every_row = rows();
    if (!every_row.length) return;
    selected = (next + every_row.length) % every_row.length;
    every_row.forEach((row, number) => {
      row.classList.toggle('selected', number === selected);
      row.setAttribute('aria-selected', String(number === selected));
    });
    field.setAttribute('aria-activedescendant', every_row[selected].id);
    every_row[selected].scrollIntoView({ block: 'nearest' });
  };
  const show = html => {
    const was_hidden = host.hidden;
    sheet.innerHTML = html;
    host.hidden = false;
    field.setAttribute('aria-expanded', 'true');
    if (was_hidden) unfold(sheet, [...sheet.children]);
  };
  const run_search = async () => {
    const words = plain(field.value).split(/\s+/).filter(Boolean);
    const ticket = ++request;
    if (!words.length) return close();
    const sections = await open_index().catch(() => null);
    if (ticket !== request) return;
    if (!sections) return show('<p class="nothing">Search did not open. Reload the page.</p>');
    const results = sections
      .map(section => ({ section, score: score_of(section, words) }))
      .filter(({ score }) => score > 0)
      .sort((previous, following) => following.score - previous.score)
      .slice(0, 8);
    if (!results.length) return show('<p class="nothing">Nothing with those words. Try just one.</p>');
    show(
      results
        .map(({ section }, number) => {
          const page = plain(section.page) === section.title_plain ? '' : `<small>${escape_html(section.page)}</small>`;
          return `<a class="result" role="option" id="result-${number}" tabindex="-1" href="${escape_html(section.address)}"><b>${escape_html(section.title)}${page}</b><span>${excerpt(section, words)}</span></a>`;
        })
        .join(''),
    );
    select(0);
  };

  field.addEventListener('focus', () => open_index().catch(() => null));
  field.addEventListener('input', run_search);
  field.addEventListener('keydown', event => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      if (host.hidden) field.blur();
      field.value = '';
      close();
    } else if (event.key === 'Enter' && !host.hidden) {
      rows()[selected]?.click();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      select(selected + (event.key === 'ArrowDown' ? 1 : -1));
    }
  });
  sheet.addEventListener('pointermove', event => {
    const row = event.target.closest('.result');
    if (row) {
      const number = rows().indexOf(row);
      if (number !== selected) select(number);
    }
  });
  sheet.addEventListener('click', () => {
    field.blur();
    setTimeout(close);
  });
  addEventListener('pointerdown', event => {
    if (!event.target.closest('.results, .search')) close();
  });
  addEventListener('keydown', event => {
    const typing = event.target.closest('input, textarea');
    if (event.key === '/' && !typing && !event.metaKey && !event.ctrlKey) {
      event.preventDefault();
      field.focus();
      field.select();
    }
  });
}

set_up_code();
set_up_on_this_page();
set_up_feedback();
set_up_tooltips();
set_up_theme();
set_up_images();
set_up_motions();
set_up_menu();
set_up_search();

const skill_button = one('#copy-skill');
skill_button?.addEventListener('click', () => copy(skill_button, one('#skill-text').textContent.trimStart()));
