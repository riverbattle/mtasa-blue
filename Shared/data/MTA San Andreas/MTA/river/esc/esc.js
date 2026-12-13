// Tela do ESC do River Battle. Dentro do jogo o cliente entrega o objeto mta e chama riverEstado e riverAbrir
// Fora do jogo (navegador comum) a tela usa dados de exemplo, para poder ser desenhada e conferida
const noJogo = typeof mta !== 'undefined' && typeof mta.triggerEvent === 'function';
const SITE = 'https://jogueriver.pro';
let estado = noJogo ? { apelido: '', ping: 0, fps: 0, jogadores: 0 } : { apelido: 'Gui_RIV', ping: 24, fps: 142, jogadores: 87 };
const ponte = {
  acao: nome => { if (noJogo) mta.triggerEvent('river', nome); else console.log('acao', nome); },
  estado: () => estado,
  teclas: () => [
    ['Andar para frente', ['W']], ['Andar para trás', ['S']], ['Esquerda', ['A']], ['Direita', ['D']],
    ['Atirar', ['MOUSE 1']], ['Mirar', ['MOUSE 2']], ['Correr', ['SHIFT']], ['Pular', ['ESPAÇO']],
    ['Agachar', ['C']], ['Recarregar', ['R']], ['Entrar no veículo', ['F']], ['Arma seguinte', ['E', 'RODA ↓']],
    ['Arma anterior', ['Q', 'RODA ↑']], ['Chat', ['T']], ['Chat do time', ['Y']], ['Voz', ['Z']],
    ['Inventário', ['TAB']], ['Mapa', ['M']], ['Placar', ['F1']], ['Print', ['F12']],
  ],
};
const ajustarEscala = () => {
  const z = Math.max(.6, Math.min(1.7, Math.min(window.innerWidth / 1600, window.innerHeight / 900)));
  document.documentElement.style.zoom = z;
};
ajustarEscala(); window.addEventListener('resize', ajustarEscala);
const q = (s, raiz = document) => raiz.querySelector(s);
const qq = (s, raiz = document) => [...raiz.querySelectorAll(s)];

function tela(nome) {
  qq('.nav button').forEach(b => b.classList.toggle('on', b.dataset.tela === nome));
  qq('main > [data-tela]').forEach(t => { t.hidden = t.dataset.tela !== nome; });
}
qq('.nav button').forEach(b => { b.onclick = () => tela(b.dataset.tela); });

qq('.anav button').forEach(b => {
  b.onclick = () => {
    qq('.anav button').forEach(x => x.classList.toggle('on', x === b));
    qq('.painel').forEach(p => { p.hidden = p.dataset.grupo !== b.dataset.grupo; });
    q('#cfg-titulo').textContent = b.textContent.trim();
  };
});

const pintarFaixa = f => {
  f.style.setProperty('--p', (f.value - f.min) / (f.max - f.min) * 100 + '%');
  const b = f.parentElement.querySelector('b');
  if (b) b.textContent = f.value + (f.dataset.sufixo || '');
};
qq('input[type=range]').forEach(f => { f.oninput = () => pintarFaixa(f); pintarFaixa(f); });
const pintarLiga = b => { b.querySelector('span').textContent = b.classList.contains('on') ? 'Ligado' : 'Desligado'; };
qq('.liga').forEach(b => { b.onclick = () => { b.classList.toggle('on'); pintarLiga(b); }; pintarLiga(b); });
qq('.sel').forEach(s => {
  const atual = document.createElement('button'); atual.className = 'sel-atual';
  const lista = document.createElement('div'); lista.className = 'sel-lista';
  const escolher = v => { s.dataset.v = v; atual.textContent = v; qq('button', lista).forEach(o => o.classList.toggle('on', o.textContent === v)); };
  for (const v of s.dataset.opcoes.split('|')) {
    const o = document.createElement('button'); o.textContent = v;
    o.onclick = () => { escolher(v); s.classList.remove('aberto'); };
    lista.append(o);
  }
  atual.onclick = e => { e.stopPropagation(); const abrir = !s.classList.contains('aberto'); qq('.sel').forEach(x => x.classList.remove('aberto')); s.classList.toggle('aberto', abrir); };
  s.append(atual, lista); escolher(s.dataset.v);
});
document.addEventListener('click', () => qq('.sel').forEach(x => x.classList.remove('aberto')));
qq('.seg').forEach(s => qq('button', s).forEach(b => { b.onclick = () => qq('button', s).forEach(x => x.classList.toggle('on', x === b)); }));
qq('[data-acao]').forEach(b => { b.addEventListener('click', () => ponte.acao(b.dataset.acao)); });

function pintarTeclas() {
  q('#teclas').innerHTML = '';
  for (const [nome, teclas] of ponte.teclas()) {
    const linha = document.createElement('div'); linha.className = 'tecla';
    const rotulo = document.createElement('span'); rotulo.textContent = nome;
    const lista = document.createElement('div');
    for (const t of [teclas[0], teclas[1]]) {
      const k = document.createElement('kbd'); k.textContent = t || '+'; if (!t) k.className = 'vazio';
      lista.append(k);
    }
    linha.append(rotulo, lista); q('#teclas').append(linha);
  }
}

function pintarEstado() {
  const e = ponte.estado();
  q('#apelido').textContent = e.apelido || 'Jogador'; q('#ping').textContent = e.ping; q('#fps').textContent = e.fps;
  q('#st-jogadores').textContent = e.jogadores; q('#st-ping').textContent = e.ping + ' ms';
}
window.riverEstado = novo => { estado = Object.assign({}, estado, novo); pintarEstado(); };
window.riverAbrir = () => { tela('inicio'); carregarEquipe(); };

let equipe = [
  { grupo: 'Founders', destaque: true, pessoas: [{ nome: 'Barros', cargo: 'Founder & Developer' }, { nome: 'Zeus', cargo: 'Founder' }, { nome: 'Yo', cargo: 'Founder' }, { nome: '/fn', cargo: 'Founder' }] },
  { grupo: 'River Squad', pessoas: [{ nome: 'Toz', cargo: 'River Squad' }, { nome: 'Molina', cargo: 'River Squad' }, { nome: '4funk1ing', cargo: 'River Squad' }, { nome: 'Barboza', cargo: 'River Squad' }] },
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
      const letra = String(p.nome).replace(/[^A-Za-z0-9]/g, '').slice(0, 1).toUpperCase();
      f.textContent = letra;
      if (p.avatar && /^https:\/\/cdn\.discordapp\.com\//.test(p.avatar)) {
        const i = new Image(); i.alt = '';
        i.onload = () => { f.textContent = ''; f.append(i); };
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
  fetch(SITE + '/api/launcher/equipe').then(r => r.ok ? r.json() : null).then(d => {
    if (!d || !Array.isArray(d.equipe) || !d.equipe.length) return;
    equipe = d.equipe.filter(g => g && Array.isArray(g.pessoas)); equipeCarregada = true; pintarEquipe();
  }).catch(() => {});
}
pintarEquipe(); carregarEquipe();
q('[data-acao=licencas]').addEventListener('click', () => tela('licencas'));

if (noJogo) { q('#cfg-msg').textContent = 'Nesta versão de teste as opções desta página ainda não são salvas'; q('#tec-msg').textContent = 'Nesta versão de teste as teclas ainda não são trocadas por aqui'; }
pintarTeclas(); pintarEstado();
setInterval(pintarEstado, 1000);
window.riverTela = tela;
