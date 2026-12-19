<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg" />
    <img src="assets/logo-light.svg" alt="RPM Bridge" width="320" />
  </picture>
</p>

# RPM Bridge

Shift lights de verdade no Linux: acende os **LEDs de RPM do Logitech G29** usando a
telemetria de **Forza Horizon 5** e **DiRT Rally 2.0**, com interface gráfica nativa
(Rust + [Tauri 2](https://tauri.app)).

> **Status:** em desenvolvimento. Ainda sem versão publicada.

## Como funciona

```
Jogo (Proton) ──UDP──▶ RPM Bridge ──sysfs──▶ /sys/class/leds/*::RPM1..5 ──▶ G29
```

- Os jogos enviam telemetria por UDP (RPM atual e máximo, marcha, velocidade).
- O RPM Bridge escuta os dois jogos ao mesmo tempo e segue o que estiver enviando dados.
- Os LEDs são controlados pelo driver do kernel (`hid-lg4ff`), sem precisar de root
  depois de instalar a regra udev.

## Requisitos

- Linux com o driver `hid-lg4ff` (padrão nos kernels das principais distros, inclusive CachyOS)
- Volante Logitech G29 no modo **PS4** (chave na base)
- WebKitGTK 4.1 (`webkit2gtk-4.1` no Arch/CachyOS)

Para conferir se o kernel expôs os LEDs:

```sh
ls /sys/class/leds | grep RPM
```

## Instalação

1. Baixe o `.tar.gz` da [última release](https://github.com/CaduGimenes/rpmbridge/releases) e extraia.
2. Instale a regra udev (uma vez só) e reconecte o volante:

   ```sh
   sudo install -m644 99-rpmbridge-leds.rules /etc/udev/rules.d/
   sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=leds
   ```

3. Rode `./rpmbridge`.

## Configurando os jogos

### Forza Horizon 5

No jogo: **Configurações → HUD e jogabilidade → Data Out**

| Opção               | Valor                               |
| ------------------- | ----------------------------------- |
| Data Out            | Ativado                             |
| Data Out IP Address | `127.0.0.1`                         |
| Data Out IP Port    | `5300` (o mesmo configurado no app) |

### DiRT Rally 2.0

Edite `hardware_settings_config.xml`, em
`~/.local/share/Steam/steamapps/compatdata/690790/pfx/drive_c/users/steamuser/Documents/My Games/DiRT Rally 2.0/hardwaresettings/`,
e ajuste a linha `udp`:

```xml
<udp enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1" />
```

## Compilando

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rustup webkit2gtk-4.1 xdotool librsvg
rustup default stable

cargo run --release
```

## Contribuindo

Veja [CONTRIBUTING.md](CONTRIBUTING.md). Os commits seguem
[Conventional Commits](https://www.conventionalcommits.org/), e as versões são geradas pelo
[release-plz](https://release-plz.dev).

## Licença

[MIT](LICENSE)
