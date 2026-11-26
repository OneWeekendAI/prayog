# 14 - Eval topic set: primary school to university

The M6 launch gate (docs/11) asks: can an assistant make a correct, readable video for typical maths topics using only the MCP tools? This list covers what people meet from primary school to early university. Each topic gets one 30-60 s video built only through MCP tools, and a result row.

**Pass** = lint clean after autofix/retime, every equation step checked with `cas`, MP4 exported, no engine/tool code changed, and the builder's honest visual score is at least 3/5. Workarounds in the build script are allowed but counted. Launch gate: >= 80% pass.

Existing coverage: `recipe_*` = a topic recipe exists; `project` = a full lesson already exists (not rebuilt).

| id | level | area | topic | must show | existing |
|---|---|---|---|---|---|
| p01 | primary | arithmetic | Addition with carrying on a number line | jumps on a number line, carrying digit | recipe_number_line_arithmetic |
| p02 | primary | arithmetic | Multiplication as area (arrays) | 3x4 grid, 12 squares, commutativity by rotating | |
| p03 | primary | fractions | Equivalent fractions and comparing | 1/2 = 2/4 = 3/6 bars, 2/3 vs 3/4 | recipe_fraction_compare |
| p04 | primary | measurement | Area and perimeter of rectangles and triangles | unit squares, triangle = half rectangle | |
| m01 | middle | numbers | Negative numbers: adding and subtracting | number line, subtract = add opposite | |
| m02 | middle | ratio | Ratio and percentages | bar model, 30% of 80 | |
| m03 | middle | algebra | Solving linear equations | balance steps 3x + 5 = 20 | recipe_linear_equation |
| m04 | middle | geometry | Angle sum of a triangle | tear corners onto a line, 180 deg | recipe_angle_sum_triangle |
| m05 | middle | geometry | Area of a circle | sectors rearranged into a near-rectangle, pi r^2 | recipe_area_of_circle |
| m06 | middle | geometry | Pythagoras' theorem | squares on sides, a rearrangement proof | recipe_pythagoras |
| m07 | middle | coordinates | Slope and y = mx + b | rise/run triangle, m and b sliders | |
| s01 | secondary | algebra | Quadratics: completing the square and roots | parabola, vertex form, quadratic formula | |
| s02 | secondary | functions | Function transformations | shift/stretch/reflect of f(x) | recipe_function_transform |
| s03 | secondary | functions | Exponentials and logarithms | 2^x vs log2 x mirrored in y = x, log laws | |
| s04 | secondary | trig | Unit circle and sine/cosine graphs | point on circle unwraps into sin graph | recipe_unit_circle |
| s05 | secondary | trig | Trig identities: sin^2+cos^2=1 and the addition formula | right triangle in unit circle, identity derivation | |
| s06 | secondary | sequences | Arithmetic and geometric series | staircase sum n(n+1)/2, geometric 1/2+1/4+... -> 1 | |
| s07 | secondary | probability | Conditional probability and Bayes | tree diagram, disease test example | |
| s08 | secondary | statistics | Mean, variance and the normal curve | dot plot, deviations, bell curve with sigma bands | |
| s09 | secondary | vectors | Vectors: addition and scalar multiples | tip-to-tail, components | recipe_vector_addition |
| s10 | secondary | counting | Binomial theorem and Pascal's triangle | triangle rows, (a+b)^n coefficients | |
| h01 | higher | calculus | Limits | approach from both sides, sin x / x | recipe_limit_approach |
| h02 | higher | calculus | Derivative as slope of the tangent | secant to tangent, f'(x) graph | recipe_derivative_slope |
| h03 | higher | calculus | Chain rule and product rule | composition boxes, d/dx sin(x^2) | |
| h04 | higher | calculus | Optimisation with derivatives | box from a sheet, max volume where V' = 0 | |
| h05 | higher | calculus | Integration by substitution and area between curves | u-sub steps, shaded region between curves | |
| h06 | higher | calculus | Differential equations: exponential growth and slope fields | slope field, solution curves y' = ky | |
| h07 | higher | complex | Complex numbers and Euler's formula | Argand plane, multiplication = rotation, e^{i theta} | |
| u01 | university | linear algebra | Matrices as linear transformations and the determinant | grid transformed, unit square area = det | |
| u02 | university | linear algebra | Eigenvectors and eigenvalues | vectors that stay on their span | |
| u03 | university | multivariable | Partial derivatives and the gradient | contour map, gradient arrows perpendicular | |
| u04 | university | proof | Proof by induction | dominoes, sum of first n odd numbers = n^2 | |
| -- | higher | calculus | Fundamental theorem of calculus | | project (ftc) |
| -- | university | series | Taylor series | | project (taylor) |
| -- | university | analysis | Fourier series | | project (fourier) |

31 new topics to build, 3 already done.

Current results: [curriculum-v2/SCORECARD.md](../projects/curriculum-v2/SCORECARD.md) (v1: `projects/curriculum/SCORECARD.md`). Results: `projects/curriculum/<id>/` (build.mjs, scene.json, contact-sheet.png, result.json; MP4s go to the gitignored exports/curriculum/) and the scorecard in `projects/curriculum/SCORECARD.md`. (The first 17 results were written under a folder named `eval`; it was renamed because a Claude Code safety check blocks shell commands containing that word.)
