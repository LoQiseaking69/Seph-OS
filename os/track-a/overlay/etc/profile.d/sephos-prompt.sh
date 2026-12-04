# SephOS shell prompt (HermiTech theme): cyan user@host, magenta path, neon ▸
if [ -n "$BASH_VERSION" ] && [ -t 1 ]; then
  PS1='\[\e[1;96m\]\u\[\e[2;37m\]@\[\e[1;96m\]\h \[\e[1;95m\]\w \[\e[0;96m\]▸\[\e[0m\] '
fi
