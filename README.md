# CIVIL CRAFT CAD/BIM — Projeto 2

Software CAD/BIM independente, separado do Projeto 1 (plugin SketchUp).

## Caixa de ferramentas

Pressione **K** ou clique em **Ver todas** na barra. Há 74 entradas distribuídas por sete grupos, incluindo as ferramentas da barra principal. A busca aceita termos como “telhado”, “piso” e “hachura”. As miniaturas mostram as formas padrão.

1. Em **Construção**, escolha **Laje** e marque os cantos opostos. Para recortar a laje, escolha **Aberturas → Abertura na laje** e clique no centro desejado.
2. Para as paredes, use **Parede → Forma da parede → Recinto**. Em **Aberturas**, escolha **Porta** ou **Janela** e clique sobre a parede. Confira o resultado em **Modelo 3D**.
3. Escolha **Selecionar** e dê dois cliques no elemento em planta para mudar as medidas. Para percursos e contornos, **Enter** conclui o desenho e **Esc** cancela.
4. Em **Vistas**, posicione uma câmera ou um corte e clique em **Abrir vista**. A vista passa a aparecer no Navegador.

Em **Construção → Cobertura** ou **Construção → Escada**, use **Forma** antes de desenhar. Escolha o telhado de uma, duas ou quatro águas ou a escada reta, em L ou em U. Para uma escada com patamar, marque só o primeiro lance. A prévia mostra a volta completa. Dê dois cliques com **Selecionar** para trocar a forma mais tarde.

Veja a [relação de ferramentas e limites por grupo](docs/COBERTURA_DAS_FERRAMENTAS.md), com as páginas consultadas da referência brasileira. A implementação cobre operações iniciais de construção, desenho, documentação e instalações. As peças de instalações são independentes e os símbolos de estrutura não realizam cálculos.

Projetos anteriores continuam legíveis. Para preservar uma cópia compatível com versões antigas, use **Arquivo → Salvar como** antes de acrescentar novos tipos de elemento.

## Primeiros passos

Um projeto novo abre na planta do térreo. Os cartões **Parede**, **Retângulo** e **Linha** ativam a ferramenta escolhida. A barra de desenho também dá acesso a **Selecionar**, **Arco**, **Face** e **Puxar**. Passe o mouse sobre um ícone para conferir o atalho.

- Para desenhar uma parede, clique no início e no fim. Em **Forma da parede**, escolha o desenho do contorno. Em **Selecionar**, clique na parede e em **Editar parede** para ver e ajustar altura, espessura e aberturas.
- Para criar um volume, marque dois cantos com **Retângulo**, escolha **Puxar**, clique na face e mova o mouse. Clique de novo para confirmar ou digite uma distância em metros e pressione **Enter**.
- Alterne entre **Planta** e **Modelo 3D** acima do desenho. Use **Esc** para cancelar o traçado, **Ctrl+Z** para desfazer e **Ctrl+Y** para refazer a edição do modelo.
- No Navegador, clique no pavimento para abrir a planta. **Exibir → Mostrar Navegador** recolhe ou restaura a lateral.
- Use **Abrir** e **Salvar** para escolher o arquivo do projeto no Windows. **Arquivo → Salvar como** grava outra cópia. Ao abrir o projeto, a última vista gravada volta a ficar ativa.

## Desenho preciso em planta

Clique em **Ferramentas → Retângulo com medidas** para abrir a planta do pavimento ativo. Clique no primeiro canto e em seguida no canto oposto. A prévia acompanha o mouse nos quatro sentidos dos eixos X/Y. A marca amarela identifica o encaixe em um vértice existente ou o alinhamento com um eixo. O encaixe em vértice usa a coordenada exata do modelo. Segure **Alt** para posicionar um ponto livre perto de outro vértice.

Confira a largura e a profundidade ou digite novas medidas em metros, usando ponto ou vírgula decimal. Campos de dimensão vazios preservam os pontos clicados. Informe a altura e confirme com **Extrudar** ou **Enter**. O retângulo vira um sólido editável e o comando fica pronto para desenhar o próximo. **Esc** descarta o desenho em andamento. Use a roda para ampliar em torno do cursor, o botão do meio para mover a planta e **Ver em 3D** para inspecionar o resultado. As vistas, cortes e pranchas usam a mesma extrusão salva no projeto.

## E4 — Criar e editar uma extrusão

1. Selecione o pavimento de trabalho e clique em **Ferramentas → Perfil por coordenadas**. Na janela, informe um par de coordenadas X Y em metros por linha, percorrendo o contorno de um polígono convexo.
2. Ajuste a altura e clique em **Criar sólido**. Clique sobre uma face na vista 3D para selecionar o objeto. **Aramado** alterna a representação.
3. Edite o perfil, a altura ou a posição X/Y/Z no pavimento e clique em **Aplicar**. **Novo** inicia outro sólido. **Excluir**, **Desfazer** e **Refazer** atuam sobre as operações da sessão.
4. Use **Arquivo → Salvar projeto** e **Abrir projeto** no seletor de arquivos do Windows. As vistas, tabelas de elementos e pranchas vinculadas usam os parâmetros salvos. A altura da base em coordenadas globais soma a cota do pavimento e a posição Z.

[Contratos, bibliotecas avaliadas e limites da etapa E4](docs/adr/E4-extrusao.md)

## E3 — Escalas físicas, estilos e documentação técnica (implementação inicial)

- **Escala real no PDF:** planta, corte, elevação e detalhe usam 1:N em milímetros físicos. A exportação é recusada quando a vista não cabe no quadro; perspectivas 3D permanecem *SEM ESCALA*.
- **Estilos por vista:** técnico, monocromático e conceitual; pena em milímetros e cor.
- **Hachuras vetoriais:** padrões diagonal/cross para seções prismáticas, com espaçamento configurado em milímetros no papel.
- **Cotas associativas simples:** medidas de paredes/lajes legadas e alturas projetadas, calculadas em metros a partir do modelo atual.
- **Ocultação experimental de arestas:** teste de interseção de raios com prismas, amostrado em segmentos; não equivale ao algoritmo preciso de visibilidade B-Rep.
- **Ajuda** abre o guia com instruções próprias incluídas na interface.

Leia [Guia operacional E3](docs/GUIA_CIVIL_CRAFT_E3.md) e [Matriz funcional original](docs/MATRIZ_FUNCIONAL_ARCHICAD_ORIGINAL.md). O manual de terceiros **não foi copiado**. A matriz utiliza documentação pública somente como referência de comportamentos.

**Uso técnico:** os desenhos ainda não incluem cotagem executiva completa, hidden-line exata, hachuras por material, bibliotecas BIM profissionais ou conformidade ABNT validada.

## E2 — Documentação e PDF vetorial (histórico)

A etapa E2 implementa o vínculo de vistas ao modelo existente:
- Plantas de pavimento derivadas dos contornos armazenados; cortes por interseção geométrica; elevações por projeção vetorial de arestas.
- A viewport mostra a geometria read-only dos elementos já gravados, sem reintroduzir as ferramentas provisórias de parede/janela/laje.
- Criação de pranchas A3, posicionamento automático inicial de vistas salvas e pré-visualização.
- **Prancha PDF vetorial** exportável diretamente ou por Conjuntos Publicadores, inclusive wireframe de vistas 3D salvas.

**Atenção:** a etapa E2 usava ajuste ao quadro. A E3 agora introduz escala real 1:N para vistas 2D e ocultação aproximada de arestas. Ainda não são desenhos executivos. Projetos vazios continuam sem geometria. Veja [E2 — documentação preliminar](docs/DOCUMENTACAO_PRELIMINAR_E2.md).

## E1 — Câmeras, cenas e Navigator

A etapa E1 adiciona ao código atual: câmeras ortogonais, perspectiva, perspectiva de dois pontos, órbita e pan; seleção por janela/cruzamento de marcadores, mapas de pavimentos/pontos de vista, vistas salvas, tabelas, conjuntos publicadores e informações do projeto.

- **Arquivo → Informações do Projeto**: cliente, local, arquiteto, fase, revisão, código e campos personalizados.
- **Mapa do Projeto**: pavimentos e viewpoints 3D, plantas, cortes, elevações e detalhes.
- **Vistas**: snapshots de câmera, opções de escala/camadas, tabelas de pavimentos, elementos e vistas.
- **Publicar**: listas vinculadas, exportação inicial JSON de vistas e CSV de tabelas.
- **Controles 3D**: Shift+meio ou direito arrastado = órbita; meio arrastado = pan; roda = zoom.
- **Seleção**: esquerda→direita = contém; direita→esquerda = cruza, aplicada aos marcadores ativados em **Exibir → Marcadores de vistas em 3D**.

**Importante:** a viewport já oferece wireframe dos elementos armazenados e a geração vetorial inicial de plantas, cortes e elevações. Ainda não há sólidos BIM B-Rep, IFC ou documentação executiva. As ferramentas de paredes, pisos/lajes e janelas de teste permanecem removidas.

Documentação detalhada: [Câmeras, cenas e publicador](docs/CAMERAS_CENAS_E_PUBLICADOR.md).

## Histórico anterior à caixa de ferramentas

As ferramentas provisórias de teste de **parede, janela e piso/laje** foram removidas. O starter possuía desenho de paredes por clique, prévias ilustrativas de paredes e lajes, quantitativos brutos demonstrativos e a casa piloto. Esses recursos não constituíam ferramentas BIM definitivas. Não havia uma ferramenta real de janela nessa base.

O aplicativo inicia com **um projeto vazio**. Oferece uma viewport de grade projetada, câmeras orbitáveis, um navegador com três mapas e salvamento de cenas. Essa configuração inicial foi substituída pelas ferramentas descritas no início deste guia.

O núcleo Rust mantém tipos legados de parede e laje para abrir arquivos antigos. A nova laje paramétrica usa o tipo de elemento `part`. O grafo numérico paramétrico e os utilitários Python de validação também permanecem disponíveis.

**Ainda não implementado:** kernel CAD B-Rep, edição de sólidos BIM avançada, editor visual por nós, importadores SKP/RFA/GSM/IFC, bibliotecas completas de componentes, cotas executivas completas e análise estrutural validada.

## Objetivo do produto

Construir uma plataforma própria de modelagem livre e paramétrica, objetos BIM responsivos, programação visual por nós e interoperabilidade com SketchUp, Revit, Archicad e Eberick, respeitando limitações de formatos e licenças. Meta de arquitetura: Rust 75% e Python 25%.

## Executar e testar

Instale Rust stable e, opcionalmente, Python 3.11+.

```powershell
cargo run --release -p civil_desktop
cargo test --workspace
python -m unittest discover -s tests -v
python python/civil_tools.py validate samples/projeto_vazio.bim.json
python python/civil_tools.py summary samples/projeto_vazio.bim.json
```

A compilação e os testes Rust/Python são realizados pelo GitHub Actions no Windows e Ubuntu; confira o status da branch antes de usar a versão.

## Organização

- `crates/civil_core/src/lib.rs` — schema legado e validação.
- `crates/civil_core/src/components.rs` — definições/instâncias BIM e grafo numérico.
- `crates/civil_core/src/documentation.rs` — vistas e exportador vetorial PDF.
- `crates/civil_core/src/technical.rs` — escala física, estilo por vista, hachuras, cotas e visibilidade amostrada.
- `crates/civil_desktop/src/main.rs` — UI de câmeras, documentação, pranchas, publicador e ajuda.
- `python/civil_tools.py` — validação e inspeção, sem `add-wall`.
- `samples/projeto_vazio.bim.json` — projeto inicial vazio.
- `samples/porta_parametrica.component.json` — teste numérico isolado de componentes (não é ferramenta de porta/janela).
- `AGENTS.md` e `docs/` — arquitetura e roadmap.

Novas ferramentas complexas devem ser implementadas com geometria e comportamento verificáveis, sem ressuscitar previews ou ferramentas fictícias usadas nos primeiros testes.

### Empurrar/Puxar em 3D

Em **Retângulo**, marque dois cantos e escolha **Puxar face em 3D**. Clique na face plana, mova o mouse para ver a altura e clique de novo para criar o sólido. Para trabalhar com uma medida exata, digite a distância em metros e pressione **Enter**. Uma medida negativa cria o volume abaixo do pavimento.

Para editar um sólido existente, pressione **P** ou selecione **Puxar**. A face sob o cursor ganha destaque. Uma distância positiva expande o sólido na direção perpendicular à face, e uma distância negativa o reduz. **Esc** cancela a prévia. **Desfazer** e **Refazer** atuam sobre cada edição confirmada. **Ferramentas → Perfil por coordenadas** permite editar as coordenadas diretamente.

A edição atua sobre faces inteiras de prismas convexos. Uma redução que eliminaria o volume ou inverteria uma aresta é bloqueada. Recortes internos e furos passantes exigem operações booleanas.

### Desenho livre, paredes e níveis

Na barra, escolha Linha, Arco, Face ou Retângulo. Em **Medidas e plano de desenho**, escolha Horizontal, Frontal ou Lateral e o afastamento do plano. Marque pontos com o mouse ou informe as duas coordenadas em metros separadas por ponto e vírgula. Encoste no vértice inicial para fechar uma face. A opção **Puxar face em 3D** abre a vista do perfil para a extrusão com o mouse ou uma distância digitada.

Em **Parede**, escolha reta, curva, recinto, traçado encadeado ou poligonal. Depois de criar a parede, **Editar parede** abre o perfil, os vínculos de altura, as camadas, as aberturas e a apresentação. Para editar uma parede existente, use **Selecionar** e clique na parede em planta ou no modelo 3D. O arquivo CSV da tabela **Quantitativos de paredes** apresenta o volume geométrico por elemento, incluindo os vãos próprios.

No mapa **Projeto**, abra **Adicionar pavimento → Referências de nível**. Escolha **Global** ou crie uma edificação com cota de origem. Para um bloco com origem em 100 m, um pavimento relativo de 3 m fica na cota global 103 m. Mover a origem atualiza os pavimentos vinculados. Reatribuir um pavimento entre referências preserva sua posição física.

Use os quatro mapas do Navegador para acessar pontos de vista, vistas e tabelas, pranchas e conjuntos de publicação. **Abrir organizador** vincula vistas às pranchas e itens aos conjuntos. Use o caminho de pasta para agrupar vistas ou pranchas. Vincular uma pasta a uma categoria cria vistas para os pontos atuais e futuros daquele tipo.

O [inventário de paredes e Navegador](docs/PAREDES_E_NAVEGADOR.html) relaciona os recursos ao manual local, informa as limitações e aponta as páginas de origem.

Em **Parede → Forma da parede → Parede curva**, escolha a construção por três pontos, centro e raio, circunferência com fim escolhido ou tangências. Com **Círculo completo**, a parede circular é um elemento único. Em **Tangências**, clique em três pontos ou bordas retas. A prévia permite escolher entre as soluções. No editor de parede, **Manter o corpo no lugar ao mudar o eixo** conserva a geometria e a posição dos vãos nas paredes de espessura constante.

Em **Pranchas → Pranchas-mestre**, crie um mestre, defina o formato do papel e acrescente linhas ou campos de carimbo. Aplique-o à prancha selecionada ou use-o como padrão para novas pranchas. As folhas vinculadas recebem as alterações na prévia e no PDF. Uma redução de papel que cortaria um quadro existente é recusada.

No **Organizador**, arraste uma vista salva até a prancha ou o conjunto de publicação desejado. Arraste uma prancha para incluí-la em um conjunto. Na **Miniatura da vista**, a roda amplia o desenho, arrastar desloca a imagem e um duplo clique volta a enquadrar.
