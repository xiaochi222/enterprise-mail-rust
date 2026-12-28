'use strict';
(() => {
  const $ = s => document.querySelector(s);
  const en = document.documentElement.lang === 'en';
  const menu = $('.menu');
  function toggle(open) {
    menu.setAttribute('aria-expanded', String(open));
    $('#menu').classList.toggle('open', open);
  }
  menu.addEventListener('click', () => toggle(menu.getAttribute('aria-expanded') !== 'true'));
  document.addEventListener('click', e => {
    if (!menu.contains(e.target)) toggle(false);
  });
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape' && menu.getAttribute('aria-expanded') === 'true') {
      toggle(false); menu.focus();
    }
  });
  const tabs = Array.from(document.querySelectorAll('[data-shot]'));
  tabs.forEach((item, index) => {
    const id = 'panel-' + item.dataset.shot;
    item.setAttribute('aria-controls', id);
    item.addEventListener('click', () => {
      tabs.forEach(t => {
        t.setAttribute('aria-pressed', String(item === t));
        document.getElementById('panel-' + t.dataset.shot).hidden = item !== t;
      });
    });
    item.addEventListener('keydown', e => {
      if (!['ArrowRight','ArrowLeft'].includes(e.key)) return;
      e.preventDefault();
      const next = tabs[(index + (e.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length];
      next.focus(); next.click();
    });
  });
  let timer;
  function notify(text) {
    const el = $('#notice');
    clearTimeout(timer);
    el.textContent = text;
    el.classList.add('visible');
    timer = setTimeout(() => el.classList.remove('visible'), 2200);
  }
  document.querySelectorAll('.copy').forEach(button => {
    button.addEventListener('click', async () => {
      const code = button.parentElement.querySelector('code');
      try {
        await navigator.clipboard.writeText(code.textContent);
        button.classList.add('done');
        setTimeout(() => button.classList.remove('done'), 1700);
        notify(en ? 'Command copied' : '已复制命令');
      } catch {
        const r = document.createRange();
        r.selectNodeContents(code);
        const sel = window.getSelection();
        sel.removeAllRanges(); sel.addRange(r);
        notify(en ? 'Selected. Copy manually.' : '已选中，请手动复制');
      }
    });
  });
  const box = $('#lightbox');
  if (box && typeof box.showModal === 'function') {
    document.querySelectorAll('.shot').forEach(a => a.addEventListener('click', e => {
      if (e.metaKey || e.ctrlKey || e.shiftKey) return;
      e.preventDefault();
      $('#lightbox strong').textContent = a.dataset.view;
      const img = $('#lightbox img');
      img.alt = a.dataset.view;
      img.referrerPolicy = 'no-referrer';
      img.src = a.href;
      box.showModal();
      document.body.classList.add('lightbox-open');
    }));
    box.addEventListener('close', () => document.body.classList.remove('lightbox-open'));
    box.addEventListener('click', e => {if (e.target === box || e.target.closest('button')) box.close()});
  }
})();
