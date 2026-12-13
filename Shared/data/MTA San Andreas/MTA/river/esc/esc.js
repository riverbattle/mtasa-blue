// Telas do River Battle dentro do jogo: abertura, menu, carregamento e pausa
// Dentro do jogo o cliente entrega o objeto mta e chama riverModo, riverEstado, riverConfig e riverTeclas
// Fora do jogo (navegador comum) a tela usa dados de exemplo, para poder ser desenhada e conferida
const noJogo = typeof mta !== 'undefined' && typeof mta.triggerEvent === 'function';
const SITE = 'https://jogueriver.pro';
const q = (s, raiz = document) => raiz.querySelector(s);
const qq = (s, raiz = document) => [...raiz.querySelectorAll(s)];
const enviar = (...args) => { if (noJogo) mta.triggerEvent('river', ...args.map(String)); else console.log('river', ...args); };
const registrar = texto => { if (noJogo) enviar('log', texto); else console.log(texto); };

const ajustarEscala = () => {
  const z = Math.max(.6, Math.min(1.7, Math.min(window.innerWidth / 1600, window.innerHeight / 900)));
  document.documentElement.style.zoom = z;
};
ajustarEscala(); window.addEventListener('resize', ajustarEscala);

// navegação
function tela(nome) {
  qq('.nav button').forEach(b => b.classList.toggle('on', b.dataset.tela === nome));
  qq('main > [data-tela]').forEach(t => { t.hidden = t.dataset.tela !== nome; });
}
qq('.nav button').forEach(b => { b.onclick = () => tela(b.dataset.tela); });
qq('.anav button').forEach(b => {
  b.onclick = () => {
    qq('.anav button').forEach(x => x.classList.toggle('on', x === b));
    qq('.painel[data-grupo]').forEach(p => { p.hidden = p.dataset.grupo !== b.dataset.grupo; });
    q('#cfg-titulo').textContent = b.textContent.trim();
  };
});
qq('[data-acao]').forEach(b => { b.addEventListener('click', () => { if (b.dataset.acao === 'licencas') tela('licencas'); else enviar(b.dataset.acao); }); });

// modo e estado
let estado = noJogo ? { apelido: '', ping: 0, fps: 0, jogadores: 0, baixando: false, progresso: 0, carga: '' } : { apelido: 'Gui_RIV', ping: 24, fps: 142, jogadores: 87, baixando: true, progresso: 420, carga: '12.4 MB de 29.6 MB' };
function pintarEstado() {
  const e = estado;
  q('#apelido').textContent = e.apelido || 'Jogador';
  q('#ping').textContent = e.ping; q('#fps').textContent = e.fps;
  q('#st-jogadores').textContent = e.jogadores; q('#st-ping').textContent = e.ping + ' ms';
  const modo = document.body.dataset.modo, baixando = modo === 'carregando' && e.baixando;
  q('#carga-barra').classList.toggle('livre', !baixando);
  q('#carga-barra i').style.width = baixando ? (e.progresso / 10) + '%' : '';
  q('#carga-texto').textContent = baixando ? 'Baixando arquivos' + (e.carga ? '  ' + e.carga : '') : '';
  q('#carga-pct').textContent = baixando ? Math.round(e.progresso / 10) + '%' : '';
}
// foto do jogador: a do Discord, guardada no site pela conta com o mesmo apelido
let fotoDe = '';
function carregarFoto() {
  const nome = estado.apelido;
  if (!nome || nome === fotoDe) return;
  fotoDe = nome;
  const img = q('#foto');
  img.src = 'img/r.png'; img.classList.remove('foto');
  fetch(SITE + '/api/launcher/foto?nome=' + encodeURIComponent(nome)).then(r => r.ok ? r.json() : null).then(d => {
    if (!d || !d.avatar || !/^https:\/\/cdn\.discordapp\.com\//.test(d.avatar) || fotoDe !== nome) { registrar('foto: sem foto no site para o apelido ' + nome); return; }
    const teste = new Image();
    teste.onload = () => { if (fotoDe === nome) { img.src = d.avatar; img.classList.add('foto'); } };
    teste.src = d.avatar;
  }).catch(e => registrar('foto: nao consegui falar com o site (' + e.message + ')'));
}
window.riverEstado = novo => { estado = Object.assign({}, estado, novo); pintarEstado(); if (document.body.dataset.modo === 'pausa' || document.body.dataset.modo === 'menu') carregarFoto(); };
let saindo = 0;
function aplicarModo(modo, antes) {
  document.body.dataset.modo = modo;
  q('#hero-sub').textContent = modo === 'pausa' ? 'Jogo em pausa' : '';
  if (modo && (modo !== antes || modo === 'pausa')) tela('inicio');
  fecharListas(); pintarEstado();
  if (modo === 'pausa' || modo === 'menu') carregarEquipe();
}
window.riverModo = modo => {
  const corpo = document.body, antes = corpo.dataset.modo;
  clearTimeout(saindo); corpo.classList.remove('saindo', 'entrando');
  // fechar a pausa: a tela some com uma transicao curta antes de sair
  if (!modo && antes === 'pausa') {
    corpo.classList.add('saindo');
    saindo = setTimeout(() => { corpo.classList.remove('saindo'); aplicarModo('', antes); }, 170);
    return;
  }
  aplicarModo(modo, antes);
  if (modo === 'pausa' && antes !== 'pausa') { void corpo.offsetWidth; corpo.classList.add('entrando'); }
};

// opções
const mandarCfg = (chave, valor) => enviar('cfg', chave, valor === true ? '1' : valor === false ? '0' : valor);
const pintarFaixa = f => {
  f.style.setProperty('--p', (f.value - f.min) / (f.max - f.min) * 100 + '%');
  const b = f.parentElement.querySelector('b');
  if (b) b.textContent = f.value + (f.dataset.sufixo || '');
};
qq('input[type=range]').forEach(f => {
  f.oninput = () => pintarFaixa(f);
  f.onchange = () => mandarCfg(f.dataset.cfg, f.value);
  pintarFaixa(f);
});
const pintarLiga = b => { b.querySelector('span').textContent = b.classList.contains('on') ? 'Ligado' : 'Desligado'; };
qq('.liga').forEach(b => {
  b.onclick = () => { b.classList.toggle('on'); pintarLiga(b); mandarCfg(b.dataset.cfg, b.classList.contains('on')); };
  pintarLiga(b);
});
qq('.seg').forEach(s => qq('button', s).forEach(b => {
  b.onclick = () => {
    if (b.classList.contains('on')) return;
    qq('button', s).forEach(x => x.classList.toggle('on', x === b)); mandarCfg(s.dataset.cfg, b.dataset.v);
    if (REINICIA[s.dataset.cfg]) pedirReinicio();
  };
}));
const fecharListas = () => qq('.sel').forEach(x => x.classList.remove('aberto'));
const POR_PAGINA = 6;
const REINICIA = { tela: true, resolucao: true };
function montarLista(s) {
  s.innerHTML = '';
  const opcoes = (s.dataset.opcoes || '').split('|').filter(Boolean);
  const paginas = Math.max(1, Math.ceil(opcoes.length / POR_PAGINA));
  let pagina = Math.max(0, Math.floor(Math.max(0, opcoes.indexOf(s.dataset.v)) / POR_PAGINA));
  const atual = document.createElement('button'); atual.className = 'sel-atual'; atual.textContent = s.dataset.v || '';
  const lista = document.createElement('div'); lista.className = 'sel-lista';
  const pintar = () => {
    lista.innerHTML = '';
    for (const v of opcoes.slice(pagina * POR_PAGINA, pagina * POR_PAGINA + POR_PAGINA)) {
      const o = document.createElement('button'); o.textContent = v; o.classList.toggle('on', v === s.dataset.v);
      o.onclick = e => { e.stopPropagation(); fecharListas(); if (v !== s.dataset.v) { s.dataset.v = v; mandarCfg(s.dataset.cfg, v); if (REINICIA[s.dataset.cfg]) pedirReinicio(); } montarLista(s); };
      lista.append(o);
    }
    if (paginas > 1) {
      const pe = document.createElement('div'); pe.className = 'sel-pag';
      const antes = document.createElement('button'); antes.className = 'seta esq'; antes.disabled = pagina === 0;
      const depois = document.createElement('button'); depois.className = 'seta dir'; depois.disabled = pagina === paginas - 1;
      const onde = document.createElement('span'); onde.textContent = (pagina + 1) + ' de ' + paginas;
      antes.onclick = e => { e.stopPropagation(); if (pagina > 0) { pagina--; pintar(); } };
      depois.onclick = e => { e.stopPropagation(); if (pagina < paginas - 1) { pagina++; pintar(); } };
      pe.append(antes, onde, depois); lista.append(pe);
    }
  };
  pintar();
  atual.onclick = e => { e.stopPropagation(); const abrir = !s.classList.contains('aberto'); fecharListas(); s.classList.toggle('aberto', abrir); };
  s.append(atual, lista);
}
qq('.sel').forEach(montarLista);
document.addEventListener('click', fecharListas);
qq('input[type=text][data-cfg]').forEach(i => {
  i.onchange = () => mandarCfg(i.dataset.cfg, i.value.trim());
  i.onkeydown = e => { if (e.key === 'Enter') i.blur(); };
});
window.riverConfig = c => {
  for (const f of qq('input[type=range][data-cfg]')) if (c[f.dataset.cfg] !== undefined) { f.value = c[f.dataset.cfg]; pintarFaixa(f); }
  for (const b of qq('.liga[data-cfg]')) if (c[b.dataset.cfg] !== undefined) { b.classList.toggle('on', !!c[b.dataset.cfg]); pintarLiga(b); }
  for (const s of qq('.seg[data-cfg]')) if (c[s.dataset.cfg] !== undefined) qq('button', s).forEach(x => x.classList.toggle('on', x.dataset.v === String(c[s.dataset.cfg])));
  for (const i of qq('input[type=text][data-cfg]')) if (c[i.dataset.cfg] !== undefined && document.activeElement !== i) i.value = c[i.dataset.cfg];
  const r = q('.sel[data-cfg=resolucao]');
  if (r && Array.isArray(c.resolucoes) && c.resolucoes.length) {
    // da maior para a menor, sem repetidas e sem as pequenas demais
    const medidas = [...new Set(c.resolucoes)].map(t => t.split(' x ').map(Number)).filter(m => m[0] >= 1024 && m[1] >= 720 || m.join(' x ') === c.resolucao);
    medidas.sort((a, b) => b[0] - a[0] || b[1] - a[1]);
    r.dataset.opcoes = medidas.map(m => m.join(' x ')).join('|'); r.dataset.v = c.resolucao || r.dataset.opcoes.split('|')[0]; montarLista(r);
  }
};

// teclas
const NOMES_TECLA = { mouse1: 'Mouse 1', mouse2: 'Mouse 2', mouse3: 'Mouse 3', mouse4: 'Mouse 4', mouse5: 'Mouse 5', mouse_wheel_up: 'Roda ↑', mouse_wheel_down: 'Roda ↓',
  arrow_l: '←', arrow_u: '↑', arrow_r: '→', arrow_d: '↓', space: 'Espaço', lshift: 'Shift', rshift: 'Shift D', lctrl: 'Ctrl', rctrl: 'Ctrl D', lalt: 'Alt', ralt: 'Alt D',
  enter: 'Enter', tab: 'Tab', backspace: 'Backspace', capslock: 'Caps', pgup: 'PgUp', pgdn: 'PgDn', insert: 'Insert', delete: 'Delete', home: 'Home', end: 'End',
  num_add: 'Num +', num_sub: 'Num -', num_mul: 'Num *', num_div: 'Num /', num_dec: 'Num .', num_enter: 'Num Enter' };
const nomeTecla = t => NOMES_TECLA[t] || (/^num_\d$/.test(t) ? 'Num ' + t.slice(4) : t.toUpperCase());
const GRUPOS = [
  ['A pé', [['forwards', 'Andar para frente'], ['backwards', 'Andar para trás'], ['left', 'Esquerda'], ['right', 'Direita'], ['fire', 'Atirar'], ['aim_weapon', 'Mirar'],
    ['next_weapon', 'Arma seguinte'], ['previous_weapon', 'Arma anterior'], ['sprint', 'Correr'], ['jump', 'Pular'], ['crouch', 'Agachar'], ['walk', 'Andar devagar'],
    ['enter_exit', 'Entrar e sair do veículo'], ['action', 'Ação'], ['look_behind', 'Olhar para trás'], ['change_camera', 'Trocar câmera'], ['zoom_in', 'Aproximar'], ['zoom_out', 'Afastar']]],
  ['Veículo', [['accelerate', 'Acelerar'], ['brake_reverse', 'Frear e dar ré'], ['vehicle_left', 'Esquerda'], ['vehicle_right', 'Direita'], ['handbrake', 'Freio de mão'], ['horn', 'Buzina'],
    ['vehicle_fire', 'Atirar'], ['vehicle_secondary_fire', 'Tiro secundário'], ['vehicle_look_left', 'Olhar à esquerda'], ['vehicle_look_right', 'Olhar à direita'], ['vehicle_look_behind', 'Olhar para trás']]],
];
const NOMES_COMANDO = { 'chatbox|chatboxsay': 'Chat', 'voiceptt|1': 'Voz', 'screenshot|': 'Foto da tela', 'enter_passenger|': 'Entrar como passageiro' };
let teclas = noJogo ? { controles: {}, comandos: [] } : { controles: { forwards: ['w', 'arrow_u'], backwards: ['s'], left: ['a'], right: ['d'], fire: ['mouse1'], aim_weapon: ['mouse2'], sprint: ['lshift'], jump: ['space'], crouch: ['c'],
  next_weapon: ['e', 'mouse_wheel_down'], previous_weapon: ['q', 'mouse_wheel_up'], enter_exit: ['f'], accelerate: ['w'], brake_reverse: ['s'], handbrake: ['space'], horn: ['h'] },
  comandos: [{ id: 'cmd:chatbox|chatboxsay|', comando: 'chatbox', argumentos: 'chatboxsay', recurso: '', teclas: ['t'] }, { id: 'cmd:voiceptt|1|', comando: 'voiceptt', argumentos: '1', recurso: '', teclas: ['z'] },
    { id: 'cmd:inventario||riv_inventario', comando: 'inventario', argumentos: '', recurso: 'riv_inventario', teclas: ['tab'] }] };
let pegando = null;
function linhaTecla(caixa, id, nome, lista, posicoes) {
  const linha = document.createElement('div'); linha.className = 'tecla';
  const rotulo = document.createElement('span'); rotulo.textContent = nome;
  const teclasDiv = document.createElement('div');
  for (let p = 0; p < posicoes; p++) {
    const k = document.createElement('kbd'), t = lista[p];
    const esta = pegando && pegando.id === id && pegando.p === p;
    k.textContent = esta ? '...' : t ? nomeTecla(t) : '+';
    k.className = esta ? 'pegando' : t ? '' : 'vazio';
    k.onclick = () => { pegando = { id, p }; enviar('capturar', id, p); pintarTeclas(); q('#tec-msg').textContent = 'Aperte a tecla nova. ESC cancela e Backspace limpa'; };
    teclasDiv.append(k);
  }
  linha.append(rotulo, teclasDiv); caixa.append(linha);
}
let grupoAtual = 'A pé';
function gruposDeTeclas() {
  const lista = GRUPOS.map(([titulo, itens]) => [titulo, itens.map(([id, nome]) => [id, nome, teclas.controles[id] || [], 2])]);
  const doJogo = teclas.comandos.filter(c => !c.recurso), doServidor = teclas.comandos.filter(c => c.recurso);
  if (doJogo.length) lista.push(['Jogo', doJogo.map(c => [c.id, NOMES_COMANDO[c.comando + '|' + c.argumentos] || (c.argumentos.startsWith('teamsay') ? 'Chat do time' : c.comando), c.teclas, 1])]);
  if (doServidor.length) lista.push(['River Battle', doServidor.map(c => [c.id, (c.comando + ' ' + c.argumentos).trim(), c.teclas, 1])]);
  return lista;
}
const ICONE_TECLAS = '<i><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="6" width="18" height="12"/><path d="M7 10h1M11 10h1M15 10h1M8 14h8"/></svg></i>';
function pintarTeclas() {
  const grupos = gruposDeTeclas();
  if (!grupos.some(g => g[0] === grupoAtual)) grupoAtual = grupos[0][0];
  const nav = q('#tec-nav'); nav.innerHTML = '';
  const bloco = document.createElement('div'); bloco.className = 'agrp';
  const rotulo = document.createElement('div'); rotulo.className = 'aglab'; rotulo.textContent = 'Teclas';
  bloco.append(rotulo);
  for (const [titulo] of grupos) {
    const b = document.createElement('button'); b.innerHTML = ICONE_TECLAS; b.append(titulo);
    b.classList.toggle('on', titulo === grupoAtual);
    b.onclick = () => { grupoAtual = titulo; q('.tec-painel').scrollTop = 0; pintarTeclas(); };
    bloco.append(b);
  }
  nav.append(bloco);
  q('#tec-titulo').textContent = grupoAtual;
  const caixa = q('#teclas'); caixa.innerHTML = '';
  for (const [id, nome, lista, posicoes] of grupos.find(g => g[0] === grupoAtual)[1]) linhaTecla(caixa, id, nome, lista, posicoes);
}
window.riverTeclas = novas => { teclas = { controles: novas.controles || {}, comandos: novas.comandos || [] }; pegando = null; pintarTeclas(); q('#tec-msg').textContent = 'Clique numa tecla e aperte a nova. ESC cancela e Backspace limpa'; };
if (!noJogo) document.addEventListener('keydown', e => { if (pegando) { pegando = null; pintarTeclas(); } });

// equipe
let equipe = [
  { grupo: 'Founders', destaque: true, pessoas: [{ nome: 'Barros', cargo: 'Founder & Developer' }, { nome: 'Zeus', cargo: 'Founder' }, { nome: 'Yo', cargo: 'Founder' }, { nome: '/fn', cargo: 'Founder' }] },
  { grupo: 'River Squad', pessoas: [{ nome: 'Toz', cargo: 'River Squad' }, { nome: 'Molina', cargo: 'River Squad' }, { nome: '4funk1ng', cargo: 'River Squad' }, { nome: 'Barboza', cargo: 'River Squad' }] },
  { grupo: 'Support', pessoas: [{ nome: 'Alves', cargo: 'Support' }, { nome: 'Gbx', cargo: 'Support' }, { nome: 'Marxzz', cargo: 'Support' }] },
];
function pintarEquipe() {
  q('#equipe').innerHTML = '';
  for (const g of equipe) {
    const bloco = document.createElement('div'); bloco.className = 'eq-grupo' + (g.destaque ? ' dest' : '');
    const h = document.createElement('h3');
    const t = document.createElement('span'); t.textContent = g.grupo;
    const n = document.createElement('em'); n.textContent = String(g.pessoas.length).padStart(2, '0');
    h.append(t, n);
    const l = document.createElement('div'); l.className = 'eq-lista';
    for (const p of g.pessoas) {
      const c = document.createElement('div'); c.className = 'eq-p';
      const f = document.createElement('div'); f.className = 'eq-foto';
      f.textContent = String(p.nome).replace(/[^A-Za-z0-9]/g, '').slice(0, 1).toUpperCase();
      if (p.avatar && /^https:\/\/cdn\.discordapp\.com\//.test(p.avatar)) {
        const i = new Image(); i.alt = '';
        i.onload = () => { f.textContent = ''; f.append(i); };
        i.onerror = () => registrar('equipe: a foto de ' + p.nome + ' nao abriu (' + p.avatar + ')');
        i.src = p.avatar;
      }
      const d = document.createElement('div'); d.className = 'eq-txt';
      const b = document.createElement('b'); b.textContent = p.nome;
      const s = document.createElement('small'); s.textContent = p.cargo;
      d.append(b, s); c.append(f, d); l.append(c);
    }
    bloco.append(h, l); q('#equipe').append(bloco);
  }
}
let equipeCarregada = false;
function carregarEquipe() {
  if (equipeCarregada) return;
  fetch(SITE + '/api/launcher/equipe').then(async r => {
    const texto = await r.text();
    let d = null;
    try { d = JSON.parse(texto); } catch (e) {}
    if (!d || !Array.isArray(d.equipe) || !d.equipe.length) {
      registrar('equipe: o site respondeu ' + r.status + ' sem a lista (rotas do launcher nao instaladas na host)');
      return;
    }
    equipe = d.equipe.filter(g => g && Array.isArray(g.pessoas)); equipeCarregada = true; pintarEquipe();
    const pessoas = equipe.flatMap(g => g.pessoas);
    registrar('equipe: ' + pessoas.length + ' pessoas, ' + pessoas.filter(p => p.avatar).length + ' com foto. Sem foto: ' + (pessoas.filter(p => !p.avatar).map(p => p.nome).join(', ') || 'ninguem'));
  }).catch(e => registrar('equipe: nao consegui falar com o site (' + e.message + ')'));
}

// rolagem suave propria
const rolagens = new WeakMap();
function rolar(el, delta) {
  let r = rolagens.get(el);
  if (!r) { r = { alvo: el.scrollTop, andando: false }; rolagens.set(el, r); }
  if (!r.andando) r.alvo = el.scrollTop;
  r.alvo = Math.max(0, Math.min(el.scrollHeight - el.clientHeight, r.alvo + delta));
  if (r.andando) return;
  r.andando = true;
  const passo = () => {
    const falta = r.alvo - el.scrollTop;
    if (Math.abs(falta) < 1) { el.scrollTop = r.alvo; r.andando = false; return; }
    el.scrollTop += falta * .28;
    requestAnimationFrame(passo);
  };
  requestAnimationFrame(passo);
}
document.addEventListener('wheel', e => {
  const el = e.target.closest('.tec-painel, .console-linhas, .pag');
  e.preventDefault();
  if (el && el.scrollHeight > el.clientHeight) rolar(el, Math.sign(e.deltaY) * 110);
}, { passive: false });

// aviso e pergunta
let avisoDoJogo = null, avisoLocal = null;
function pintarAviso() {
  const a = avisoLocal || avisoDoJogo;
  q('#aviso').classList.toggle('aberto', !!a);
  if (!a) return;
  q('#aviso-titulo').textContent = String(a.titulo || '').replace(/\s*\[[A-Z0-9]+\]\s*$/, '') || 'River Battle';
  q('#aviso-texto').textContent = a.texto || '';
  const caixa = q('#aviso-botoes'); caixa.innerHTML = '';
  const botoes = a.botoes || [];
  for (let i = 0; i < botoes.length; i++) {
    const b = document.createElement('button');
    b.className = 'btn' + (botoes.length > 1 && i === 0 ? ' ghost' : '');
    b.textContent = botoes[i];
    b.onclick = () => { if (a === avisoLocal) { avisoLocal = null; pintarAviso(); if (a.aoClicar) a.aoClicar(i); } else enviar('aviso', i); };
    caixa.append(b);
  }
}
window.riverAviso = a => { avisoDoJogo = a; pintarAviso(); };
function pedirReinicio() {
  avisoLocal = { titulo: 'Fechar o jogo', texto: 'Essa mudança só vale depois de fechar e abrir o jogo de novo\nQuer fechar agora?', botoes: ['Depois', 'Fechar agora'], aoClicar: i => { if (i === 1) enviar('sair'); } };
  pintarAviso();
}

// console
const cLinhas = q('#console-linhas'), cEntrada = q('#console-entrada');
let cHistorico = [], cPosicao = 0;
window.riverConsole = linhas => {
  for (const l of linhas) {
    const d = document.createElement('div'); d.textContent = l;
    if (l.startsWith('> ')) d.className = 'meu';
    cLinhas.append(d);
  }
  while (cLinhas.childElementCount > 400) cLinhas.firstChild.remove();
  cLinhas.scrollTop = cLinhas.scrollHeight;
};
window.riverConsoleLimpar = () => { cLinhas.innerHTML = ''; };
window.riverConsoleAberto = aberto => {
  q('#console').classList.toggle('aberto', aberto);
  if (aberto) { cEntrada.focus(); cLinhas.scrollTop = cLinhas.scrollHeight; } else cEntrada.blur();
};
cEntrada.onkeydown = e => {
  if (e.key === 'Enter') {
    const v = cEntrada.value.trim(); cEntrada.value = '';
    if (!v) return;
    if (cHistorico[cHistorico.length - 1] !== v) cHistorico.push(v);
    if (cHistorico.length > 60) cHistorico.shift();
    cPosicao = cHistorico.length;
    enviar('console', v);
  } else if (e.key === 'ArrowUp') {
    if (cPosicao > 0) cPosicao--;
    cEntrada.value = cHistorico[cPosicao] || ''; e.preventDefault();
  } else if (e.key === 'ArrowDown') {
    if (cPosicao < cHistorico.length) cPosicao++;
    cEntrada.value = cHistorico[cPosicao] || ''; e.preventDefault();
  }
};
q('#console').addEventListener('mouseup', () => { if (!String(window.getSelection())) cEntrada.focus(); });

pintarEquipe(); pintarTeclas(); pintarEstado();
if (noJogo) enviar('pedir'); else carregarEquipe();
window.riverTela = tela;
