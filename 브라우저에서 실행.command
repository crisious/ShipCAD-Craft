#!/bin/zsh
set -eu
cd "${0:A:h}"
export PATH="$HOME/.cargo/bin:$PATH"
if [[ -x ./shipcad-ai ]]; then
    program="./shipcad-ai"
else
    program="./target/debug/shipcad-ai"
    if [[ ! -x "$program" ]]; then
        cargo build --locked
    fi
fi
export SHIPCAD_LISTEN=127.0.0.1:8787
echo "브라우저가 열리지 않으면 http://127.0.0.1:8787/ 에 접속하세요."
echo "작업하는 동안 이 창을 열어 두세요. 설계를 저장한 뒤 Control + C로 종료하세요."
exec "$program" --web --open-browser
