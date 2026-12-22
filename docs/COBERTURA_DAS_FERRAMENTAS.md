# Ferramentas do Civil Craft

Clique em **Ver todas** ou pressione **K**. Busque pelo nome ou escolha um dos grupos. Para desenhar uma sequência de segmentos, marque os pontos e pressione **Enter**. Para fechar um polígono, clique no primeiro ponto ou pressione **Enter**. **Esc** cancela o traçado.

A coluna **Páginas** indica onde consultar o assunto no *Guia de Referência do Archicad 29*, edição brasileira. O índice de diálogos da p. 4284 e os grupos de ferramentas das pp. 3778–3780 orientaram este levantamento. Os recursos são implementações próprias do Civil Craft. A cobertura é parcial, inclusive nos grupos com ferramentas de mesmo nome. A organização da caixa é fixa. A personalização de grupos e de painéis por usuário permanece pendente.

## Barra principal e seleção

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Selecionar, Área de seleção | Clique em um elemento ou marque dois cantos. Da esquerda para a direita, inclua o que couber. No sentido inverso, inclua o que cruzar a área. É possível excluir o conjunto. | A seleção por área é retangular. Faltam filtros combinados por atributos e edição coletiva dos parâmetros. | 583–596, 608–614 |
| Medir | Marque pontos na planta para consultar distâncias. Limpe com **Esc**. | A medida é temporária. Use uma cota para registrá-la no desenho. | 624 |
| Linha, Arco, Retângulo, Face e Puxar | Desenhe uma face em planta. Em **Puxar**, clique na face, mova o mouse e confirme a distância em 3D. | A edição direta de prismas tem restrições de forma. Faltam operações booleanas gerais. | 1429, 1628, 2352–2368 |
| Parede | Em **Forma da parede**, escolha reta, cadeia, curva, polígono ou recinto. Em **Editar parede**, ajuste seção, eixo, materiais e vínculos de altura. | Paredes poligonais usam seção simples. As junções calculadas em planta não garantem a união dos sólidos em 3D. | 801–826, 4289–4296 |

## Construção

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Pilar, Viga | Posicione um pilar e ajuste a rotação ou o deslocamento do topo. Marque as extremidades da viga e defina o desnível. | Seções retangulares, sem composição por vários segmentos ou perfis de aço de catálogo. | 827–897, 905 |
| Treliça | Marque as extremidades e ajuste a altura, as seções e o número de divisões. | Banzos paralelos com diagonais alternadas. A geometria não dimensiona os perfis. | 1623–1627 |
| Laje, Cobertura | Escolha **Forma** na cobertura e marque cantos opostos. A opção de duas águas permite cumeeira horizontal ou vertical. A de quatro calcula os espigões e cria um ápice em plantas quadradas. | Contorno retangular. Todas as águas compartilham inclinação e altura dos beirais. Faltam contornos livres e ajustes por água. | 908–959, 1055–1064, 4297–4302, 4308–4310 |
| Membrana, Malha de terreno | Defina um retângulo. Na membrana, ajuste o arco e a espessura. No terreno, informe as cotas dos quatro cantos e do centro. | Uma abóbada extrudida e um terreno com cinco pontos. Faltam cascas de revolução, malhas irregulares e edição livre da triangulação. | 992–1052, 1068–1074, 4303–4307, 4311–4312 |
| Escada, Rampa, Guarda-corpo | Em **Forma**, escolha escada reta, em L ou em U. Marque o início e o fim do primeiro lance. O patamar horizontal e o segundo lance acompanham a escolha. Trace a rampa ou o percurso dos postes de forma independente. | A rampa é reta. O patamar tem a profundidade da largura do lance. O U não tem vão central. Faltam leques, patamares personalizados e guarda-corpo vinculado. | 1218–1262, 1344–1418, 1619–1622 |
| Parede cortina | Marque o eixo. Defina a grade de montantes, travessas e painéis. | Fachada reta com divisões regulares. Faltam substituição de painéis individuais e componentes de abertura. | 1107–1133 |
| Zona | Contorne o ambiente e informe nome e pé-direito. A etiqueta mostra área e volume. | A área vem do polígono manual. O volume é a área vezes o pé-direito. As paredes e coberturas não recortam a zona automaticamente. | 1076–1105, 4313–4321 |
| Forma livre | Desenhe um polígono. Ajuste altura, escala e deslocamento do topo. | Seções inferior e superior correspondentes. Faltam edição topológica arbitrária e subdivisão de faces. | 1429, 4322–4326 |
| Objeto (mesa), Luminária | Clique para colocar uma mesa ou uma luminária pendente. Ajuste dimensões e posição. | Um modelo por ferramenta. Faltam catálogo de famílias, biblioteca GDL e simulação luminotécnica. | 4327–4359 |

### Como escolher a forma

- Em **Cobertura → Forma**, compare as plantas em miniatura. Com duas águas, escolha a direção da cumeeira. Com quatro, o Civil Craft acompanha o maior lado do retângulo. Edite a inclinação em **Configurar**. Para instalar uma claraboia, marque um ponto afastado da cumeeira e dos espigões. O guia ilustra os encontros nas pp. 916–924 e os recortes na p. 952.
- Em **Escada → Forma**, considere a esquerda ou a direita de quem sobe. O comprimento indicado vai até o início do patamar. Com 15 degraus, por exemplo, o programa coloca 7 no primeiro lance e 8 no segundo. A profundidade do piso e a altura do espelho permanecem uniformes. Essa divisão automática é uma escolha do Civil Craft. Consulte os exemplos de traçado e patamares nas pp. 1220–1223, 1231–1232 e 1238–1241 do guia.
- Para mudar uma peça já desenhada, dê dois cliques nela com **Selecionar**, escolha outra miniatura e confira a prévia antes de aplicar. Se a claraboia passar a cruzar um encontro, desloque-a ou ajuste as medidas.

## Aberturas

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Porta, Janela | Clique na parede. Em **Editar parede → Aberturas**, escolha uma ou duas folhas, sentido, marco e ângulos independentes para planta e 3D. | Esquadrias retangulares de abrir sobre paredes verticais. Na parede curva, cada vão pode ocupar até um quarto de volta. O vidro aparece opaco. | 1591–1610, 4360–4369, 4446–4457 |
| Janela de canto | Clique na junção de duas paredes retas. | Duas janelas editáveis separadamente após a inserção. Falta o vínculo permanente de canto. | 1611–1612, 4484 |
| Vão livre, Abertura na laje | Clique na parede ou dentro da laje. Para alterar o recorte, edite o elemento que o contém. | Vãos retangulares passantes. Na parede, os intervalos ao longo do eixo devem ser distintos. A laje aceita um recorte. | 1062, 1482–1513, 1605 |
| Claraboia | Marque o centro na cobertura. Ajuste as dimensões e os deslocamentos na peça. | Um recorte retangular com moldura por cobertura, inteiramente dentro de uma água. Sem painel móvel e sem inserção em membranas. | 1613–1617, 4370–4373 |
| Fim de parede | Clique junto à extremidade. Em **Editar parede → Acabamento das pontas**, ajuste a espessura ou desative o acabamento. | Perfil retangular da altura da parede vertical. Faltam perfis próprios e retornos de camadas. | 1618, 4428–4429 |

## Desenho, cotas e texto

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Polilinha, Spline, Círculo, Elipse, Ponto quente | Marque o caminho, o centro e o raio, os cantos do retângulo da elipse ou o ponto de referência. | Curvas representadas por segmentos. Faltam alças Bézier e arcos elípticos editáveis. | 2352–2370, 4408–4409, 4430–4431 |
| Trama, Eixo, Grelha | Delimite uma trama de linhas paralelas, desenhe um eixo identificado ou distribua eixos em um retângulo. | Padrão linear e grelha ortogonal uniforme. | 2334–2349, 2426–2431, 4405–4407, 4425–4427 |
| Figura | Escolha PNG, JPEG, BMP ou TIFF e marque dois cantos. | Incorpora uma prévia de até 1.024 pixels no maior lado. Arquivo de entrada de até 16 MiB. Sem vínculo de atualização externa. | 2372–2373, 4432–4433 |
| Cota linear, radial, angular, de nível e de elevação | Para ângulo, indique o vértice e depois os dois lados. As cotas de nível e elevação usam a cota do pavimento mais o desnível. | As cotas manuais dependem dos pontos indicados. Faltam vínculos a arestas editadas e cadeias de cotagem automática. | 2379–2425, 4374–4387 |
| Texto, Rótulo, Nuvem de revisão | Escreva uma linha, marque a ponta e o texto de uma chamada ou envolva a alteração com uma nuvem retangular identificada. | Até 240 caracteres. Faltam texto rico, propriedades automáticas e integração com histórico de revisões. | 4388–4396, 4423–4424 |
| Norte, Escala gráfica | Indique uma direção ou o comprimento a dividir. | São símbolos manuais. Confira a orientação do projeto e a escala física da vista antes de imprimir. | Recursos próprios |

## Vistas e pranchas

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Corte, Elevação, Elevação interior | Posicione o marcador na planta e abra a vista. Para elevação, indique o observador e a direção do olhar. Na elevação interior o segundo clique também define o limite de profundidade. | Elevação interior única. Faltam conjuntos automáticos por ambiente e filtros por recinto. | 1809–1853, 4410–4420 |
| Detalhe, Folha de trabalho | Delimite o detalhe por centro e raio ou a folha por dois cantos. | Enquadramentos em planta. Ainda faltam desenhos independentes com reconstrução seletiva. | 1863–1880, 4421–4422 |
| Câmera | Marque o observador e o alvo. Ajuste alturas e campo de visão. | Perspectiva estática. Faltam percursos e animação entre câmeras. | 3222, 4434–4436 |
| Desenho na prancha | Abra o Organizador, escolha uma vista salva e posicione-a na prancha. | Vistas internas. Faltam desenhos externos vinculados, atualização de fontes e seleção de páginas de PDF. | 2374–2377, 2499, 4397–4404 |

Ao usar **Abrir vista**, o Civil Craft registra a vista no Navegador e acompanha a edição dos pontos do marcador. Se você excluir o marcador, a vista conserva a última posição para preservar as pranchas. Ao desfazer a exclusão, o vínculo volta a funcionar. Uma vista salva com câmera própria mantém o enquadramento registrado ao salvar.

## Instalações e estrutura

| Ferramentas | Como usar | Limite atual | Páginas |
|---|---|---|---|
| Tubo, Duto, Bandeja de cabos | Trace o percurso e ajuste seção, espessura, altura do eixo e inclinação. | Trechos geométricos independentes. Faltam encaixe automático das conexões e continuidade lógica de redes. | 2912–2917, 2922–2959 |
| Ramal, Cotovelo, Transição, Tomada elétrica | Marque o ramal em T, defina três pontos para o cotovelo, indique o comprimento da redução de tubo ou posicione a tomada. | Geometrias avulsas. Não há ligação automática com outros trechos ou paredes. | 2916–2920, 2959 |
| Terminal de ar, Equipamento de ar, Válvula | Posicione a peça e ajuste tamanho, rotação e altura. | Componentes independentes, sem dimensionamento ou simulação do sistema. | 2918–2920, 2969–2989 |
| Carga pontual 2D, Carga linear 2D, Carga de área 2D | Indique ponto, segmento ou retângulo e informe o valor da carga. | Símbolos de documentação. Faltam modelo analítico, combinações e cálculo. | 3079–3084 |
| Apoio pontual, linear, de área e vínculo estrutural | Marque a posição ou a extensão do símbolo. | Representação 2D sem cálculo ou condições de contorno de um modelo analítico. | 3045–3055 |

**Uso técnico.** A geração de geometria e de símbolos não verifica estabilidade, acessibilidade, dimensionamento ou conformidade normativa. Para os demais recursos do produto, consulte a [matriz funcional](MATRIZ_FUNCIONAL_ARCHICAD_ORIGINAL.md) e o [guia inicial](../README.md).
