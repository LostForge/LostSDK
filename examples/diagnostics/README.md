# LostSDK Diagnóstico

## Windows x64

Extraia o arquivo ZIP em uma pasta gravável e abra **Testar.cmd**.
Ele executa 100 rodadas, grava um relatório de texto e salva a imagem do painel
na mesma pasta. Cada rodada verifica memória, alinhamento, exclusão mútua,
escrita e leitura de arquivo, UDP local, recorte gráfico, botões simulados,
mixagem PCM e a chamada de espera. Uma falha em qualquer rodada permanece no
resultado. O teste de espera verifica o retorno da chamada, sem medir precisão.

Para escolher nomes e quantidade de rodadas, abra o PowerShell nessa pasta.

```powershell
./diagnostics.exe --repeat 100 --report resultado.txt --preview painel.bmp
```

São aceitas de 1 a 1000 rodadas. Os arquivos de saída precisam de nomes novos.
O PC marca vídeo, estéreo e controle do console como `UNTESTED`. A imagem é
uma captura gerada em memória. Nenhum dispositivo do PS4 foi validado.

## Orbis OS

Use o ELF sem assinatura apenas em ambiente homebrew autorizado.
O app precisa de rede local inicializada e de uma pasta privada gravável.
O arquivo temporário `lostsdk-diagnostics.tmp` é criado em modo exclusivo e
removido após o teste. O relatório é gravado no primeiro nome disponível,
de `lostsdk-report-00.txt` a `lostsdk-report-99.txt`, e enviado ao canal de
depuração. Falha de gravação ativa o bit 4. Para caminhos específicos, configure
`LOSTSDK_SMOKE_FILE` e `LOSTSDK_REPORT_FILE` na compilação. Escolha arquivos
distintos que ainda não existam.

1. Confira as barras vermelha, verde, azul e branca e o marcador em movimento.
   Pressione X para aprovar ou círculo para reprovar a imagem.
2. Com o volume baixo, confira o tom à esquerda e depois à direita.
   Triângulo repete o som. Solte e pressione X ou círculo para registrar o áudio.
3. Use as quatro direções do D-pad, gire os dois analógicos até os extremos
   e pressione L2 e R2. Cada indicador fica verde ao cumprir o requisito.
4. Pressione Options para finalizar. O limite normal é de 7200 quadros.
   Em caso de falha na abertura de um dispositivo, os demais são testados
   de forma independente. O tempo de execução pode ser reduzido.

As confirmações são manuais e podem ser registradas uma vez por sessão.
Sem confirmação o teste fica pendente. Guarde modelo, firmware, hash do ELF,
relatório e código de saída. Execute também os testes individuais de desconexão,
suspensão e retomada descritos em HARDWARE.md.

## Resultado

O processo soma os bits aplicáveis.

| Valor | Significado |
| --- | --- |
| 0 | Todos os testes aplicáveis à plataforma passaram |
| 1 | Algum teste falhou |
| 2 | Alguma verificação nativa ficou pendente |
| 4 | Erro nos argumentos ou na gravação dos resultados |

`test_flags` registra os bits dos testes antes da gravação do relatório.
A compatibilidade com PS4 FAT, Slim e Pro segue sem verificação.
