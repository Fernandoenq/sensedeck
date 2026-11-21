# 🕹️ SUPER ESTUDO & ESPECIFICAÇÃO TÉCNICA: ECOSSISTEMA DE CONTROLES SONY PLAYSTATION

> **Documento Oficial de Engenharia Reversa e Especificação de Hardware**  
> **Destinado a:** Implementação de drivers, emuladores e utilitários nativos em Rust (SenseDeck / Craft Anything).  
> **Autor:** Antigravity / SenseDeck Architecture  
> **Data:** Novembro de 2026  

---

## 📑 ÍNDICE GERAL
1. [Visão Geral & Matriz de Identificação (VID/PID)](#1-visão-geral--matriz-de-identificação)
2. [DualShock 3 (PlayStation 3) — Arquitetura & Protocolo](#2-dualshock-3-ps3)
3. [DualShock 4 (PlayStation 4 - v1 e v2) — Arquitetura & Protocolo](#3-dualshock-4-ps4)
4. [DualSense (PlayStation 5) — Arquitetura & Protocolo](#4-dualsense-ps5)
5. [DualSense Edge (PlayStation 5 Pro) — Arquitetura & Protocolo](#5-dualsense-edge-ps5-pro)
6. [Tabela Comparativa de Recursos de Hardware](#6-tabela-comparativa-de-recursos)
7. [Diretrizes de Desenho Vetorial Anatômico (UI/UX no egui)](#7-diretrizes-de-desenho-vetorial-anatômico)
8. [Arquitetura Unificada de Software para o SenseDeck](#8-arquitetura-unificada-de-software)

---

## 1. VISÃO GERAL & MATRIZ DE IDENTIFICAÇÃO

Todos os controles oficiais fabricados pela Sony Interactive Entertainment compartilham o mesmo **Vendor ID (VID)** USB:
$$\text{VENDOR\_ID} = \text{0x054C} \quad (1356 \text{ decimal})$$

### Matriz de Modelos e Product IDs (PID)

| Modelo | Revisão / Código | PID (Hex) | PID (Dec) | Tipo de Conexão | Tamanho Relatório USB | Tamanho Relatório BT |
|---|---|---|---|---|---|---|
| **DualShock 3** | CECHZC2 / Batoh | `0x0268` | 616 | Mini-USB / BT 2.0+EDR | 49 bytes | 49 bytes |
| **DualShock 4 (v1)** | CUH-ZCT1x | `0x05C4` | 1476 | Micro-USB / BT 2.1+EDR | 64 bytes (ID 0x01) | 78 bytes (ID 0x11) |
| **DualShock 4 (v2)** | CUH-ZCT2x | `0x09CC` | 2508 | Micro-USB / BT 2.1+EDR | 64 bytes (ID 0x01) | 78 bytes (ID 0x11) |
| **DualSense** | CFI-ZCT1W | `0x0CE6` | 3302 | USB-C / BT 5.1 | 64 bytes (ID 0x01) | 78 bytes (ID 0x31) |
| **DualSense Edge**| CFI-ZCP1 | `0x0DF2` | 3570 | USB-C / BT 5.1 | 64 bytes (ID 0x01) | 78 bytes (ID 0x31) |
| **PlayStation Access**| CFI-ZAC1 | `0x0E53` | 3667 | USB-C / BT 5.1 | 64 bytes | 78 bytes |

---

## 2. DUALSHOCK 3 (PS3)

O DualShock 3 é notável por uma característica única na história dos videogames: **todos os seus botões frontais e direcionais são analógicos (possuem sensibilidade de pressão de 8 bits, de 0 a 255).**

### 2.1 O Handshake Obrigatório de Inicialização (USB)
O DualShock 3 **NÃO envia relatórios de entrada espontaneamente** quando conectado via USB no Windows. Ele permanece em modo de espera inerte até que o host envie um comando `GET_REPORT` de Feature:
- **Requisição USB Control Transfer:**
  - `bmRequestType`: `0xA1` (Class Interface Device-to-Host)
  - `bRequest`: `0x01` (`GET_REPORT`)
  - `wValue`: `0x03F2` (Feature Report `0xF2`)
  - `wIndex`: `0x0000` (Interface 0)
  - `wLength`: `17` bytes
Após o envio desse pacote, o controle começa a transmitir seu fluxo de entrada a cada 10ms.

### 2.2 Estrutura do Pacote de Entrada (Input Report — 49 Bytes)
```
Byte 00: Report ID (0x01)
Byte 01: Reservado (0x00)
Byte 02: Botões Digitais 1 (Select, L3, R3, Start, Up, Right, Down, Left)
Byte 03: Botões Digitais 2 (L2 digital, R2 digital, L1, R1, Triângulo, Círculo, X, Quadrado)
Byte 04: Botão PS (Bit 0: 0x01)
Byte 05: Reservado
Byte 06: Analógico Esquerdo X (0 = Esquerda, 128 = Centro, 255 = Direita)
Byte 07: Analógico Esquerdo Y (0 = Cima, 128 = Centro, 255 = Baixo)
Byte 08: Analógico Direito X
Byte 09: Analógico Direito Y
Bytes 10-13: Reservados
Bytes 14-25: PRESSÃO ANALÓGICA DOS BOTÕES (0 a 255 cada):
  - [14]: D-Pad Cima       - [18]: Triângulo
  - [15]: D-Pad Direita    - [19]: Círculo
  - [16]: D-Pad Baixo      - [20]: X
  - [17]: D-Pad Esquerda   - [21]: Quadrado
  - [22]: L1               - [24]: L2 analógico
  - [23]: R1               - [25]: R2 analógico
Bytes 40-41: Acelerômetro Eixo X (10-bit little endian)
Bytes 42-43: Acelerômetro Eixo Y
Bytes 44-45: Acelerômetro Eixo Z
Bytes 46-47: Giroscópio Eixo Z (Yaw)
```

### 2.3 Pacote de Saída (Output Report — Motores e LEDs)
- **Tamanho:** 49 bytes (USB)
- **Comando dos Motores:**
  - `Motor Pequeno (Direito - Alta rotação, liga/desliga):` Byte `[02]` (`0x00` = Desligado, `0x01` = Ligado).
  - `Motor Grande (Esquerdo - Baixa rotação com força variável):` Byte `[04]` (Intensidade de `0x00` a `0xFF`).
- **LEDs de Jogador:** Byte `[09]` (Bits 1 a 4 acendem os 4 LEDs vermelhos: LED 1 = `0x02`, LED 2 = `0x04`, LED 3 = `0x08`, LED 4 = `0x10`).

---

## 3. DUALSHOCK 4 (PS4)

O DualShock 4 introduziu o **Touchpad capacitivo de 2 toques**, o sensor **IMU de 6 eixos de alta precisão (giroscópio + acelerômetro)** e a **Barra de Luz RGB frontal**.

### 3.1 Modos de Comunicação: USB vs. Bluetooth
* **USB (Cabo):** Usa Report ID `0x01` fixo, tamanho de 64 bytes. Não necessita de checksum CRC32.
* **Bluetooth:** Usa Report ID `0x11` com 78 bytes. 
  - **Exigência Crítica de CRC32:** Os últimos 4 bytes (`[74..77]`) DEVEM conter o checksum CRC32 de todo o pacote precedido pelo byte de cabeçalho `0xA1` (para relatórios de entrada) ou `0xA2` (para relatórios de saída). Sem o CRC32 válido, o controle ignora totalmente o pacote de saída.

### 3.2 Estrutura do Pacote de Entrada HID do DS4
```
Byte 00: Report ID (0x01 no USB / 0x11 no BT)
(Se BT: deslocamento de +2 bytes no cabeçalho)
Offset Base USB:
Byte 01: Analógico Esquerdo X (0-255)
Byte 02: Analógico Esquerdo Y (0-255)
Byte 03: Analógico Direito X (0-255)
Byte 04: Analógico Direito Y (0-255)
Byte 05: D-Pad (Bits 0..3: 0=Norte, 1=NE, 2=Leste... 8=Neutro) + Face Buttons (Bits 4..7: Quadrado, X, Círculo, Triângulo)
Byte 06: Botões de Ombro & Sistema (L1, R1, L2 digital, R2 digital, Share, Options, L3, R3)
Byte 07: Contador de Pacotes (Bits 2..7) + Botão PS (Bit 0) + Clique do Touchpad (Bit 1)
Byte 08: Gatilho Analógico L2 (0 a 255)
Byte 09: Gatilho Analógico R2 (0 a 255)
Bytes 13-18: Giroscópio Eixos X, Y, Z (int16 signed)
Bytes 19-24: Acelerômetro Eixos X, Y, Z (int16 signed)
Byte 30: Status da Bateria (0-100%) e Cabo Conectado
Bytes 35-43: DADOS DO TOUCHPAD:
  - Byte [35]: ID do Pacote do Touch
  - Toque 1: Ativo (Bit 7 invertido), ID (Bits 0..6), Coordenada X (12 bits: 0 a 1919), Coordenada Y (12 bits: 0 a 942)
  - Toque 2: Ativo, ID, Coordenada X e Y
```

### 3.3 Pacote de Saída do DS4 (Output Report)
- **Barra de Luz RGB:**
  - Vermelho: Byte `[06]` (USB) / `[08]` (BT)
  - Verde: Byte `[07]` (USB) / `[09]` (BT)
  - Azul: Byte `[08]` (USB) / `[10]` (BT)
- **Vibração Dupla:**
  - Motor Direito (Rumble Leve): Byte `[04]` (USB) / `[06]` (BT) — 0 a 255
  - Motor Esquerdo (Rumble Forte): Byte `[05]` (USB) / `[07]` (BT) — 0 a 255
- **Piscar do LED (Flash On/Off):**
  - Tempo Aceso: Byte `[09]` (USB) / `[11]` (BT)
  - Tempo Apagado: Byte `[10]` (USB) / `[12]` (BT)

---

## 4. DUALSENSE (PS5)

O controle do PS5 é a obra-prima tecnológica da Sony, substituindo motores de massa excêntrica por **atuadores hápticos de bobina de voz (Voice-Coil)** e incorporando **motores elétricos com engrenagens e codificadores ópticos nos gatilhos L2 e R2 (Gatilhos Adaptativos)**.

### 4.1 Modos e Fórmulas dos Gatilhos Adaptativos
O gerador de efeitos (`TriggerEffectGenerator`) aceita 11 bytes de configuração por gatilho:
* **Modo Resistência (`0x21`):** Início do curso (0-9) e força estática (0-8).
* **Modo Arco (`0x22`):** Resistência elástica que cresce até um ponto de liberação (snap).
* **Modo Galope / Choppy (`0x23`):** Vibração alternada simulando passos de montaria.
* **Modo Semi-Automático (`0x25`):** Gatilho de parada rígida com disparo súbito.
* **Modo Automático (`0x26`):** Metralhadora com recuo de alta frequência.
* **Modo Máquina (`0x27`):** Coice contínuo com ajuste de frequência e período.

### 4.2 Indicadores e Iluminação
- **Lightbar RGB:** Contorno duplo em volta do Touchpad.
- **LEDs de Jogador (Player LEDs):** 5 micro-LEDs brancos abaixo do Touchpad (indica Jogador 1 a 4).
- **LED do Microfone:** LED âmbar no botão Mute (0 = Apagado, 1 = Aceso fixo, 2 = Pulsando).

---

## 5. DUALSENSE EDGE (PS5 PRO)

O DualSense Edge mantém 100% da compatibilidade com o protocolo do DualSense padrão, mas **expande o relatório HID com novos dados físicos de hardware**.

### 5.1 Novos Botões Físicos no Relatório HID
No relatório de entrada de 64 bytes (USB) / 78 bytes (BT):
* **Byte 33 e Byte 34 (Bits Estendidos de Entrada):**
  - **Fn Esquerdo:** Pressionar a aleta `Fn` abaixo do stick analógico esquerdo ativa o Bit 0 do byte estendido.
  - **Fn Direito:** Pressionar a aleta `Fn` abaixo do stick analógico direito ativa o Bit 1.
  - **Paddle Traseiro Esquerdo (LB):** Ativa o Bit 2.
  - **Paddle Traseiro Direito (RB):** Ativa o Bit 3.
  - **Status das Travas Físicas de Gatilho (Trigger Stops):**
    - Bits 4 e 5: Posição da trava mecânica do L2 (`00` = Curso Longo, `01` = Curso Médio, `10` = Curso Curto).
    - Bits 6 e 7: Posição da trava mecânica do R2 (`00` = Curso Longo, `01` = Curso Médio, `10` = Curso Curto).

### 5.2 Memória Onboard de Perfis
O Edge possui memória EEPROM interna capaz de guardar 4 perfis de mapeamento independentes do sistema operacional, permitindo troca instantânea segurando `Fn + Triângulo/Círculo/X/Quadrado`.

---

## 6. TABELA COMPARATIVA DE RECURSOS

| Recurso de Hardware | DualShock 3 | DualShock 4 | DualSense | DualSense Edge |
|---|---|---|---|---|
| **Tecnologia de Vibração** | 2 Motores Rotativos (ERM) | 2 Motores Rotativos (ERM) | Dual Voice-Coil Háptico | Dual Voice-Coil Háptico |
| **Gatilhos L2/R2** | Analógicos de pressão | Analógicos de pressão | Adaptativos com Motor | Adaptativos + Trava Física |
| **Touchpad** | Não | Multitoque (1920x942) | Multitoque (1920x1080) | Multitoque Preto com Textura |
| **Giroscópio / Acelerômetro** | 6 Eixos (10-bit) | 6 Eixos (16-bit calibrado)| 6 Eixos (16-bit calibrado)| 6 Eixos (16-bit calibrado) |
| **Barra de Luz (LED)** | 4 LEDs vermelhos | Barra de Luz RGB frontal | Lightbar em torno do Touch | Lightbar em torno do Touch |
| **Botões de Função Extras** | Select / Start | Share / Options | Create / Options / Mic | Create / Options / Mic + **2 Fn** |
| **Alavancas Traseiras** | Não | Não | Não | **2 Paddles (LB / RB)** |
| **Microfone & Alto-falante** | Não | Alto-falante mono | Mic Array + Speaker estéreo | Mic Array + Speaker estéreo |

---

## 7. DIRETRIZES DE DESENHO VETORIAL ANATÔMICO (UI/UX NO EGUI)

Para renderizar cada modelo de forma fidedigna no `egui::Painter`:

### 7.1 Geometria do DualShock 4 (`draw_dualshock4`)
* **Silhueta dos Grips:** Mais cilíndricos e retos que o PS5. Base do corpo mais estreita na cintura central.
* **Touchpad:** Retângulo com cantos arredondados (proporção 2:1), ladeado por dois botões ovais verticais finos (`SHARE` e `OPTIONS`).
* **Lightbar Frontal:** Trapézio com chanfro no topo da carcaça iluminado na cor do perfil com efeito de brilho translúcido (glow).
* **Analógicos:** Sticks côncavos com depressão central circular e anel de borda texturizado.

### 7.2 Geometria do DualSense Edge (`draw_dualsense_edge`)
* **Acabamento Bi-color Especial:** Carcaça branca com queixo central em **Preto Piano Brilhante (`#0D0D11`)**.
* **Touchpad Preto:** Fundo do touchpad em grafite escuro com contorno luminoso da Lightbar.
* **Aletas Fn:** Dois botões trapezoidais escuros projetando-se suavemente para fora abaixo dos anéis de contenção dos analógicos.
* **Paddles Traseiros:** Silhuetas metálicas estilizadas nas laterais inferiores dos grips (`[LB]` e `[RB]`).

### 7.3 Geometria do DualShock 3 (`draw_dualshock3`)
* **Silhueta Clássica:** Grips curtos e cônicos, ausência total de touchpad no centro.
* **Painel Central Retrô:** Botão `PS` circular grande em relevo no centro exato, com botões retangulares arredondados `SELECT` e `START` à meia altura.
* **LEDs de Jogador no Topo:** 4 retângulos horizontais no topo. O LED ativo brilha em **Vermelho Escarlate (#FF1E27)**.
* **Analógicos em Cúpula (Domo Convexo):** Esferas convexas arredondadas para cima (com relevo pontilhado característico do PS3).

---

## 8. ARQUITETURA UNIFICADA DE SOFTWARE PARA O SENSEDECK

```
               ┌────────────────────────────────────────────────────────┐
               │           SenseDeck Core Application (Rust)            │
               └──────────────────────────┬─────────────────────────────┘
                                          │
                  ┌───────────────────────┴───────────────────────┐
                  ▼                                               ▼
     ┌────────────────────────┐                      ┌────────────────────────┐
     │  Device Abstraction    │                      │  Modular UI Visualizer │
     │  (src/protocol.rs)     │                      │  (src/ui.rs)           │
     └────────────┬───────────┘                      └────────────┬───────────┘
                  │                                               │
      ┌───────────┼───────────┬───────────┐           ┌───────────┼───────────┬───────────┐
      ▼           ▼           ▼           ▼           ▼           ▼           ▼           ▼
  DualSense   DualSense    DualShock   DualShock  DualSense   DualSense    DualShock   DualShock
   (0x0CE6)     Edge          4           3        Render       Edge           4           3
              (0x0DF2)    (0x05C4/    (0x0268)                 Render       Render      Render
                           0x09CC)
                  │
                  ▼
     ┌────────────────────────┐
     │   Virtual Controller   │
     │   (ViGEm XInput/DS4)   │ ──► [ Jogos PC / Epic Games / Game Pass ]
     └────────────────────────┘
```

---
*Fim da Especificação Técnica Oficial.*
