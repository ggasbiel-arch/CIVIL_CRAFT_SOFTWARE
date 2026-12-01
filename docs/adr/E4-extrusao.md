# ADR E4 — Extrusão vertical de perfis convexos

## Decisão

O primeiro operador constrói prismas com faces planas em Rust. Cada registro `extrusion` armazena ID persistente, pavimento, perfil local XY ordenado, altura positiva, translação XYZ relativa à cota do pavimento e propriedades JSON. O fechamento do perfil é implícito. A caixa de entrada também aceita a repetição explícita do primeiro ponto. A edição regenera a geometria mantendo o vínculo com o ID.

As coordenadas são `f64` em metros. A tolerância linear é de 0,0000001 m. Para manter essa resolução, coordenadas locais e globais e dimensões ficam no intervalo de ±10 milhões de metros. O operador aceita 3 a 128 vértices. Para cada aresta orientada, todos os vértices não incidentes devem estar do mesmo lado, afastados da reta por mais que a tolerância. Esse teste quadrático limitado admite ambas as orientações e rejeita cruzamentos, reentrâncias, sobreposições e arestas degeneradas.

A malha indexada contém duas faces de tampa e uma face lateral por aresta. Os índices dos vértices identificam posição no anel e tampa. A orientação externa das faces independe da ordem de entrada. Somente o ID do elemento representa uma identidade persistente após mudança da topologia. A planta usa o contorno transformado, o corte usa seu intervalo de interseção com o plano vertical e a elevação usa suas arestas.

A seleção por clique testa triângulos das faces na projeção da câmera e escolhe a menor profundidade no ponto clicado. O preenchimento usa ordenação de faces pela profundidade média. Interpenetrações e faces que atravessam a câmera exigirão recorte e buffer de profundidade. Desfazer/refazer guarda alterações de um sólido por operação durante a sessão do documento. Abrir ou criar projeto reinicia o histórico.

## Alternativas avaliadas

- **Open CASCADE Technology** oferece topologia B-Rep, curvas, operações booleanas e ferramentas de reparo em C++. A integração exigiria bindings, empacotamento Windows e revisão da distribuição sob LGPL 2.1 com exceção. É candidato para superfícies curvas e operações gerais. [Projeto e licença](https://github.com/Open-Cascade-SAS/OCCT)
- **Truck** oferece modelagem topológica em Rust sob Apache-2.0. Evitaria a fronteira C++, mas a adoção de suas operações gerais requer ensaios de tolerância e recuperação com os modelos do Civil Craft. [Projeto e licença](https://github.com/ricosjp/truck)

O esquema paramétrico permite trocar o algoritmo gerador. A escolha atual cobre a primeira extrusão e reutiliza a documentação prismática existente. Perfis côncavos, furos, booleanas, edição de subelementos e gizmos ficam para operações futuras. A seleção por arrasto da base continua aplicada aos marcadores.
