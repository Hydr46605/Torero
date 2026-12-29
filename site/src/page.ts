const menu = document.querySelector<HTMLButtonElement>('.menu')!;
const header = document.querySelector('header')!;
const nav = document.querySelector<HTMLElement>('nav')!;
menu.hidden = false;
function closeMenu() {
  menu.setAttribute('aria-expanded', 'false');
}
menu.addEventListener('click', () => {
  const wasOpen = menu.getAttribute('aria-expanded') === 'true';
  menu.setAttribute('aria-expanded', String(!wasOpen));
  if (!wasOpen) nav.querySelector('a')?.focus({ preventScroll: true });
});
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && menu.getAttribute('aria-expanded') === 'true') {
    closeMenu();
    menu.focus();
  }
});
document.addEventListener('click', e => {
  if (!menu.contains(e.target as Node)) closeMenu();
});
header.addEventListener('focusout', e => {
  if (!header.contains(e.relatedTarget as Node | null)) closeMenu();
});

const motion = matchMedia('(prefers-reduced-motion: no-preference)');
const examples = document.querySelectorAll<HTMLElement>('.sample');
const options = document.querySelectorAll<HTMLButtonElement>('.selectors button');
document.querySelector<HTMLElement>('.selectors')!.hidden = false;
const recipe = document.querySelector<HTMLSelectElement>('#recipe')!;
recipe.closest('label')!.hidden = false;
function selectProgram(id: string) {
  recipe.value = id;
  document.querySelectorAll<HTMLElement>('[data-program]').forEach(el => {
    el.hidden = el.dataset.program !== id;
  });
  document.querySelectorAll<HTMLElement>('[data-mode]').forEach(el => {
    el.hidden = el.dataset.mode !== (id === 'poll' ? 'poll' : 'command');
  });
}
recipe.onchange = () => selectProgram(recipe.value);
selectProgram(recipe.value);
const reveal = (el: HTMLElement) => {
  if (!motion.matches) return;
  el.animate([{opacity: 0, transform: 'translateY(12px)'}, {opacity: 1, transform: 'none'}],
    {duration: 390, easing: 'cubic-bezier(.21,.83,.27,1)'});
};
options.forEach((option, index) => {
  const sample = examples[index];
  const id = sample.dataset.recipe!;
  sample.hidden = index !== 0;
  sample.querySelector<HTMLAnchorElement>('.use')!.onclick = () => selectProgram(id);
  option.onclick = () => {
    options.forEach((button, i) => {
      button.setAttribute('aria-pressed', String(index === i));
      examples[i].hidden = index !== i;
    });
    reveal(sample);
  };
  const form = sample.querySelector('form')!;
  const reply = sample.querySelector<HTMLElement>('.reply')!;
  const message = reply.querySelector('p')!;
  const votes = reply.querySelector<HTMLElement>('.votes');
  const choices = reply.querySelectorAll('button');
  form.hidden = false;
  form.onsubmit = event => {
    event.preventDefault();
    const fields = new FormData(form);
    const count = fields.get('snapshot');
    const name = fields.get('name')?.toString().trim() || 'there';
    switch (id) {
      case 'ping': message.textContent = 'Pong!'; break;
      case 'hello': message.textContent = `Hello, ${name}!`; break;
      case 'vote': message.textContent = 'Which route?'; break;
      case 'poll': message.textContent = 'When should we meet?'; break;
      case 'visible': message.textContent = count ? `Visible members: ${count}` : 'Member count unavailable.'; break;
    }
    if (votes) votes.hidden = false;
    choices.forEach(choice => choice.setAttribute('aria-pressed', 'false'));
    reveal(reply);
  };
  choices.forEach(choice => {
    choice.onclick = () => {
      choices.forEach(button => button.setAttribute('aria-pressed', String(button === choice)));
      if (id === 'vote' && votes) {
        message.textContent = `${choice.textContent} it is.`;
        votes.hidden = true;
        form.querySelector('button')!.focus({ preventScroll: true });
      }
    };
  });
});

const entrance = new IntersectionObserver(entries => {
  for (const { target, isIntersecting } of entries) {
    if (!isIntersecting) continue;
    target.classList.add('entering');
    entrance.unobserve(target);
  }
});
document.querySelectorAll('.intro, .features > div, .steps, .trouble, .sign').forEach(el => entrance.observe(el));
