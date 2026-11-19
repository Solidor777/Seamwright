# Cloth simulation reference candidates

This list proposes references to fill the known gaps of the cloth-simulation skill, and gives each one a licence or access note, because open-source code under a licence compatible with GPL-3.0 can be ported directly into Seamwright. The search date is 2026-11-12. Sources already held by the skill (for example Bridson 2002 and 2003, Li 2020 IPC, Li 2021 codimensional IPC, Wu 2022 Schwarz, Buffet 2019, ContourCraft, Miguel 2012 to 2014, Narain 2012, Wang 2021 wrinkles, Blender) are not proposed again.

How to read "Verified". "yes" means I opened the page, or read the first pages of the paper PDF, and the entry says what I read. "no" means the page could not be opened (reason given) or I only saw a search-result description. WebFetch returns summaries of pages, so licence statements marked "licence file read" come from fetching the repository's own licence file and reading its first lines; the rest come from the repository page.

## Summary table

| Gap | Best candidates (short names) | Coverage after adding them |
| --- | --- | --- |
| 1 Dressing (placement, ramped seam closing, re-posing) | Wolff custom-fit garments (code), Bolt 2025, Igarashi marker placement (unverified) | Partial for garment-on-avatar shaping; none found for ramped seam closing and re-posing |
| 2 Pattern-making rules (grading, seam allowance, sewing order, strain-aware flattening) | GarmentCode (code), FreeSewing (code), Igarashi 2008 seam allowance, Wang and Tang compression-garment patterns, Wang and Huang grading (unverified) | Partial; sewing order not found |
| 3 Layer order and untangling | Baraff-Witkin-Kass 2003, Volino 2006 (unverified), Bolt 2025 | Partial; layer-order inference not found |
| 4 Friction | ASTM D3108 and D3412 (yarn only), IPC toolkit friction potentials, IPC supplement | Partial for solver form; none found for cloth-on-cloth values and for a fabric friction standard |
| 5 IPC numerics and newer GPU contact | IPC supplement, IPC toolkit, cubic barrier (Ando 2024) with its solver, barrier-free augmented Lagrangian, Lan 2022 and Mil2, libuipc | Full for numerics; code for GPU contact exists but is CUDA, not wgpu |
| 6 Render-time wrinkles | Kumar-Khurana-Narain 2026, Chen 2021 (unverified), Rohmer 2010 (unverified), Gillette real-time (unverified) | Partial |
| 7 Bending models | Bergou 2006, Wardetzky 2007, Tamstorf-Grinspun 2013, Choi-Ko 2002 (unverified) | Full for Bergou and Tamstorf-Grinspun; Choi-Ko only unverified |
| 8 Measurement standards and datasets | ASTM index page, ASTM D1388, ISO catalogue entries (unverified), JIS L 1096 (unverified) | Partial for standards; none found for friction and shear standards and for open parameter datasets |
| 9 GPU solvers for wgpu | VBD paper, Gaia, Newton solvers, jspdown cloth (WebGPU XPBD), Tight-Inclusion, Lan 2022, Mil2 | Partial; no Rust or wgpu cloth code with CCD found |
| 10 Open code, datasets, body models | GarmentCode, Anny, MHR, MakeHuman and MPFB2 assets, ppf-contact-solver, libuipc, Wolff code | Partial to full for code; body models have two permissive options |
| 11 Garment features | Pressure sensor taxonomy 2025, interfacing thesis 1987, fold and pleat sources (unverified) | Weak; mostly none found |
| 12 Mesh generation and remeshing | Spade, CDT (C++), Pixar tailoring talk 2022, r-adaptive cloth 2026 | Partial; quad-dominant meshing for cloth not found as code |

## Gap 1: Dressing

- **Custom fit garments (research code)**, Katja Wolff and co-authors, code from the 2023 paper on garments with body movement, GitHub
  - Link: https://github.com/katjawolff/custom_fit_garments
  - Kind: code repository
  - Licence or access: MIT (licence file read, "Copyright (c) 2020 katjawolff"). C++ with CMake.
  - Fills: a worked example of building a garment shape directly on a 3D avatar from boundary curves the user draws, and re-adjusting it across several scanned poses. It is the closest open code to "re-posing a dressed avatar".
  - Limits: the README calls it research code that can break if tools are used in the wrong order. It builds garment shape from the body; it does not place flat sewing-pattern pieces or close seams.
  - Verified: yes (repository page and licence file opened)

- **Bolt: Clothing Virtual Characters at Scale**, Leaf, Minor, Daviet, Chentanez, Klar, Quigley, 2025, arXiv 2504.17614
  - Link: https://arxiv.org/abs/2504.17614
  - Kind: paper
  - Licence or access: open access on arXiv; no code link on the page
  - Fills: a three-stage production flow (transfer garment to a new body while optimising the 2D pattern and keeping seams, drape and untangle garments one at a time, then rig). Useful as the order of operations for automatic dressing and for re-fitting a garment to another body.
  - Limits: no code; layering is handled only as sequential untangling.
  - Verified: yes (arXiv abstract page opened; full text not read)

- **Marker-based garment placement and relaxation**, Igarashi group, University of Tokyo (cloth.pdf)
  - Link: https://www-ui.is.s.u-tokyo.ac.jp/~takeo/papers/cloth.pdf
  - Kind: paper
  - Licence or access: unknown
  - Fills: user marks matching points on garment and body; the cloth is grown around them by simple relaxation before manual refinement.
  - Limits: description comes from a search-result summary only.
  - Verified: no (not opened)

## Gap 2: Pattern-making rules

- **GarmentCode and PyGarment**, Korosteleva and Sorkine-Hornung, 2023, SIGGRAPH Asia (TOG); code and dataset repository
  - Link: https://github.com/maria-korosteleva/GarmentCode
  - Kind: code repository
  - Licence or access: MIT (licence file read, "Copyright (c) 2024 Maria Korosteleva"). Python. The repository page does not state a body-model licence; a mirror's description says full body-shape meshes cannot be shared because of the SMPL licence (search-result statement, not read in the repository).
  - Fills: a pattern description in code (panels, edges, interfaces, stitches) with design and body-measurement presets, plus scripts that sample and simulate garments. It shows how parametric patterns and made-to-measure sizing can be expressed, and it is a source of sewing-pattern structure for stitching and sewing order.
  - Limits: Python, not Rust; grading and seam allowance are not described on the page I read.
  - Verified: yes (repository page and licence file opened)

- **FreeSewing monorepo**, Joost De Cock and community, JavaScript
  - Link: https://github.com/freesewing/freesewing
  - Kind: code repository
  - Licence or access: MIT (licence file read, "Copyright (c) 2022 Joost De Cock"). The GitHub repository is archived since 2 April 2025 and the page says development moved to Codeberg.
  - Fills: an open parametric pattern-drafting library (measurement-driven designs and plugins), usable as a reference for drafting rules and seam allowance conventions. A FreeSewing documentation page on tapering seams (found by search, not opened) discusses how offset corners are trimmed.
  - Limits: the page I read does not confirm which features cover grading or seam allowance; the Codeberg home was not opened.
  - Verified: yes for licence and status; features not confirmed

- **Automatically Adding Seam Allowance to Cloth Pattern**, Y. Igarashi, T. Igarashi, H. Suzuki, 2008, SIGGRAPH late-breaking program
  - Link: https://www.is.ocha.ac.jp/~yuki/seamAllowance/index-e.html
  - Kind: paper (poster and PDF)
  - Licence or access: copyright page, no code licence
  - Fills: seam allowance built as an iso-contour of a distance field around the pattern, with four seam types, and corner handling where a curved and a straight seam meet so the allowances match after folding. A clean algorithm for seam allowance outlines.
  - Limits: short poster; no code.
  - Verified: yes (page opened)

- **Pattern Computation for Compression Garment by a Physical/Geometric Approach**, Charlie C. L. Wang and Kai Tang, extended version of a 2008 symposium paper
  - Link: https://mewangcl.github.io/pubs/CADSPM08Compress.pdf
  - Kind: paper
  - Licence or access: author-hosted PDF
  - Fills: the inverse of ordinary flattening for stretch fabric: compute 2D meshes that, once folded onto a body, give a chosen strain distribution. This is the closest thing found to strain-aware flattening.
  - Limits: first page only read (abstract and introduction); the extended text may use a simple material model. Not checked against a modern shell model.
  - Verified: yes (first page read; remainder not read)

- **Strain-controlled flattenable meshes**, Purdue design group, IJAMT
  - Link: https://engineering.purdue.edu/cdesign/wp/wp-content/uploads/2016/06/Optimal-fitting_IJAMT.pdf
  - Kind: paper
  - Licence or access: author-hosted PDF
  - Fills: per search-result description, flattens patches while limiting stretch, with allowed strain depending on material (under 1 percent for leather, about 10 percent for neoprene).
  - Limits: description only.
  - Verified: no (server returned 503)

- **Three Dimensional Pattern Grading Based on Deformable Body Features and 3D Developable Surface**, Wang and Huang, 2011, J. Fiber Bioengineering and Informatics
  - Link: https://global-sci.com/article/86785/three-dimensional-pattern-grading-based-on-deformable-body-features-and-3d-developable-surface
  - Kind: paper
  - Licence or access: unknown
  - Fills: per search-result description, generates full size sets by flattening 3D garments made on parameterised mannequins.
  - Limits: description only; this is probably the "Wang and Huang grading paper" the skill lists as not staged.
  - Verified: no (server returned 403)

## Gap 3: Layer order and untangling

- **Untangling Cloth**, Baraff, Witkin, Kass, 2003, SIGGRAPH (ACM TOG 22(3))
  - Link: https://history.siggraph.org/?p=115940
  - Kind: paper (the page links to the ACM entry, https://doi.org/10.1145/882262.882357)
  - Licence or access: ACM, likely paywalled; the Pixar-hosted copy I tried redirected to a generic page
  - Fills: describes a history-free cloth-to-cloth method based on a global intersection analysis each step, able to repair tangled initial states, plus a cloth-solid method called flypapering. It is the basis for starting from a penetrated pattern layout.
  - Limits: I read only the abstract page, not the paper, so the algorithm details are not checked.
  - Verified: yes for the abstract page; paper text not read

- **Resolving surface collisions through intersection contour minimization**, Volino and Magnenat-Thalmann, 2006, ACM TOG 25(3)
  - Link: https://dblp.uni-trier.de/rec/journals/tog/VolinoM06.html
  - Kind: paper
  - Licence or access: ACM, likely paywalled
  - Fills: the intersection-contour minimisation method that the skill only cites. A later paper cited in the search summary reports that it behaves unpredictably without orientation or history.
  - Limits: seen only through search-result summaries.
  - Verified: no (not opened)

- **ContourCraft (statement about layer order)**, arXiv 2405.09522, already in the skill
  - Link: https://arxiv.org/html/2405.09522v2
  - Kind: paper
  - Licence or access: page prints CC BY-NC-SA 4.0 for the paper; the page says the code URL would be disclosed on acceptance
  - Fills: not a new source; it confirms that this work does not define an explicit layer order and fails when garments are entangled so that the order cannot be inferred, and it names Implicit Untangling and a layer-order-based method as the ones that need an inner-to-outer order.
  - Limits: shown only to document the gap.
  - Verified: yes (page opened)

## Gap 4: Friction

- **ASTM textile standards index (friction entries)**, ASTM
  - Link: https://store.astm.org/products-services/standards-and-publications/standards/textile-standards.html
  - Kind: standard (index page)
  - Licence or access: standards are paid; the page notes that using AI on ASTM standards is prohibited, so I took only the numbers and titles
  - Fills: names the only textile friction standards on the index: D3108/D3108M-13(2020), friction of yarn against a solid, and D3412/D3412M-13(2020), friction of yarn against yarn. This pins down what the "named test standards" gap contains.
  - Limits: both are yarn tests, not fabric-on-fabric or fabric-on-skin. The index lists no fabric friction method.
  - Verified: yes (page opened)

- **IPC toolkit, friction potentials**, Ferguson and collaborators, C++ with Python bindings
  - Link: https://github.com/ipc-sim/ipc-toolkit
  - Kind: code repository
  - Licence or access: MIT (licence file read, "Copyright (c) 2020-2025 Zachary Ferguson")
  - Fills: a library with smooth and lagged dissipative friction potentials ready to port, with the sliding-basis construction that goes with them.
  - Limits: no friction coefficient data; the page does not describe the friction model parameters in detail.
  - Verified: yes (repository page and licence file opened)

- **Technical supplement to Incremental Potential Contact (friction implementation, sections 8 and 9)**, Li and others, 2020
  - Link: https://cims.nyu.edu/gcl/papers/2020-IPC-A-Technical.pdf
  - Kind: paper (supplement)
  - Licence or access: open PDF with an ACM permission notice
  - Fills: section 8 builds the tangent-space sliding basis for each of the four contact types, which is the solver-ready part of friction under barrier contact. Section 9 (friction implementation) I did not read.
  - Limits: no coefficient values.
  - Verified: yes (pages 1 to 4 read; page 5 onward not read)

## Gap 5: IPC numerics and newer GPU contact

- **Technical supplement to Incremental Potential Contact**, Li, Ferguson, Schneider, Langlois, Zorin, Panozzo, Jiang, Kaufman, 2020, ACM TOG 39(4), article 49
  - Link: https://cims.nyu.edu/gcl/papers/2020-IPC-A-Technical.pdf
  - Kind: paper (supplement, 6 pages)
  - Licence or access: open PDF
  - Fills: exactly the missing numerics. A speed-up bound on the largest feasible step set by the culling distance divided by twice the largest per-vertex search-direction component, used when it is not much below the exact bound; conservative CCD that asks for a step reaching a fraction of the current gap (0.8 for mesh primitives, 0.9 for the plane case) instead of rescaling an exact time of impact; a post-step intersection check with step halving; the barrier stiffness rule (initial value from balancing the barrier and elastic gradients with a lower bound tied to the Hessian diagonal and mass, then doubling when pairs become very close and the distance is shrinking, with an upper bound of 100 times the lower bound); and handling of nearly parallel edge-edge distances.
  - Limits: written for IPC with Newton solves; thin-shell thickness is covered by the separate codimensional paper already in the skill.
  - Verified: yes (pages 1 to 4 read)

- **IPC toolkit**, Ferguson and collaborators
  - Link: https://github.com/ipc-sim/ipc-toolkit
  - Kind: code repository
  - Licence or access: MIT (licence file read)
  - Fills: the barrier function with derivatives, an adaptive barrier stiffness routine, CCD (broad and narrow phase), and a function that returns the maximum collision-free step. It is the reference implementation to port from.
  - Limits: C++ and CPU; no physics or solver. The page does not say which exact update rule the stiffness routine uses, so compare with the supplement.
  - Verified: yes

- **A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness**, Ryoichi Ando, 2024, ACM TOG 43(6), article 224
  - Link: https://doi.org/10.1145/3687908 (the ACM page redirect was not followed); implementation at https://github.com/st-tech/ppf-contact-solver
  - Kind: paper plus code
  - Licence or access: ACM paper; code is Apache-2.0 (licence file read, "Apache License, Version 2.0")
  - Fills: replaces the logarithmic barrier with a cubic one and ties stiffness to the elasticity, so that tight strain-limiting gaps are workable. The solver's repository page says the core is Rust, with GPU backends for CUDA, ROCm and Metal plus a SIMD CPU backend, single precision, a per-triangle strain limit, pinning and bend stiffness controls, and fabric presets said to match real measurements. This is the closest existing open code to Seamwright's own stack.
  - Limits: GPU backends are not wgpu; the repository page says the penetration-free guarantee holds only when a solution is found, and the solver is meant for offline use. I did not read the paper itself.
  - Verified: yes for the repository; paper not opened

- **Robust and Efficient Penetration-Free Elastodynamics without Barriers**, Zheng, Luo, Li, arXiv 2512.12151
  - Link: https://arxiv.org/abs/2512.12151
  - Kind: paper (code on the project page given in the abstract page: https://simulation-intelligence.github.io/barrier-free)
  - Licence or access: open on arXiv; code licence not checked
  - Fills: an alternative to log barriers: constrained optimisation with an augmented Lagrangian that adds new contact pairs at once, updates multipliers instead of growing penalty stiffness, and keeps the active set small. Reported speed-up over a GPU IPC method of up to 103 times on contact-heavy scenes.
  - Limits: the code page was not opened; it targets elastodynamics generally, not cloth specifically.
  - Verified: yes (arXiv page opened)

- **Penetration-free Projective Dynamics on the GPU**, Lan, Ma, Yang, Zheng, Li, Jiang, 2022, ACM TOG 41(4), article 69
  - Link: https://www.math.ucla.edu/multiples/publication/lan2022pdipc.pdf
  - Kind: paper
  - Licence or access: open PDF with an ACM permission notice
  - Fills: puts an IPC-style barrier into projective dynamics, redoes the collision projection for CCD and barriers, uses a GPU Jacobi variant (A-Jacobi) for the global solve and a new root finder for CCD. Reported 7.7 to 26.8 frames per second at 265K degrees of freedom.
  - Limits: first page read; no code link seen.
  - Verified: yes (first page read)

- **Efficient GPU Cloth Simulation with Non-distance Barriers and Subspace Reuse (Mil2)**, Lan, Lu, Long, Yuan, Li, He, Wang, Jiang, Yang, 2024, ACM TOG 43(6)
  - Link: https://arxiv.org/abs/2403.19272
  - Kind: paper
  - Licence or access: open on arXiv; no code link on the page
  - Fills: a barrier-style weight in projective dynamics that depends on how long a contact has lived rather than on distance, so it avoids per-iteration distance queries; claims every triangle stays untangled; claims about one order of magnitude over fast cloth simulators; uses subspace reuse for low frequencies.
  - Limits: no code; the abstract page names no GPU API.
  - Verified: yes (abstract page opened)

- **libuipc**, spiriMirror, C++ and Python
  - Link: https://github.com/spiriMirror/libuipc
  - Kind: code repository
  - Licence or access: Apache-2.0 (licence file read)
  - Fills: a whole GPU IPC pipeline (CCD, contact assembly, fused PCG with an optional multilevel additive Schwarz preconditioner) for cloth, soft bodies and threads. A search-result description says it runs on CUDA.
  - Limits: CUDA only as far as I know; repository page not opened.
  - Verified: licence file read; description from search results (repository page not opened)

- **StiffGIPC**, Huang, Lu, Lin, Komura, Li, arXiv 2411.06224
  - Link: https://arxiv.org/abs/2411.06224
  - Kind: paper
  - Licence or access: open on arXiv; the page says the code will be open-sourced on acceptance, and shows no repository link
  - Fills: a GPU multilevel additive Schwarz preconditioner and a C2-continuous cubic strain-limiting energy with an analytic eigensystem, which suits stiff cloth membranes.
  - Limits: no code seen; the page does not discuss a penetration guarantee.
  - Verified: yes (abstract page opened)

## Gap 6: Render-time wrinkles

- **Dynamic Wrinkling on Coarsely-Meshed Cloth**, Kumar, Khurana, Narain, 2026, Computer Graphics Forum
  - Link: https://rupeshkmr.github.io/wrinkle-dynamics/
  - Kind: paper plus project page
  - Licence or access: page states no licence; a code repository is said to be linked
  - Fills: two-way coupling between a coarse base mesh and a wrinkle field (amplitude and frequency vary in space), with a phase reconstruction step that gives temporally coherent wrinkles. It extends the 2021 static framework.
  - Limits: I did not open the code link, so licence and language are unknown.
  - Verified: yes (project page opened)

- **Fine Wrinkling on Coarsely Meshed Thin Shells**, Z. Chen, H.-Y. Chen, Kaufman, Skouras, Vouga, 2021, ACM TOG 40(5)
  - Link: https://par.nsf.gov/servlets/purl/10333495
  - Kind: paper
  - Licence or access: public-access copy
  - Fills: the base-surface-plus-wrinkle-field model: tension-field theory gives the coarse shape, and an amplitude and phase field gives the wrinkles. This is the foundation of the 2026 paper.
  - Limits: search-result description only.
  - Verified: no (file over the size limit of the fetch tool)

- **Animation Wrinkling: Augmenting Coarse Cloth Simulations with Realistic-Looking Wrinkles**, Rohmer, Hahmann, Cani, 2010, SIGGRAPH Asia
  - Link: https://imagine.inrialpes.fr/people/Damien.Rohmer/documents/publications/10_sigasia_wrinkle/10_sigasia_wrinkle.html
  - Kind: paper
  - Licence or access: author page
  - Fills: per search-result description, wrinkle geometry from curve-based deformers placed where the coarse stretch tensor shows compression, with space-time placement for coherence.
  - Limits: description only.
  - Verified: no (connection closed)

- **Real-Time Dynamic Wrinkling of Coarse Animated Cloth**, Gillette, Peters, Vining, Eurographics (SCA)
  - Link: https://diglib.eg.org/items/b49d82b6-969d-4928-9f0c-77822f573bd3/full
  - Kind: paper
  - Licence or access: unknown
  - Fills: per search-result description, wrinkles generated from the stretch tensor with GPU tessellation at real-time rates, aimed at game cloth with no reference shape.
  - Limits: description only.
  - Verified: no (server returned 403)

## Gap 7: Bending models

- **A Quadratic Bending Model for Inextensible Surfaces**, Bergou, Wardetzky, Harmon, Zorin, Grinspun, 2006, Eurographics Symposium on Geometry Processing
  - Link: https://cs.columbia.edu/cg/pdfs/9_QuadBend.pdf
  - Kind: paper
  - Licence or access: author-hosted PDF with an Eurographics copyright line
  - Fills: the original quadratic model. It writes bending energy through the Laplace-Beltrami operator, which is unchanged under isometric deformation, so the energy is quadratic in positions with a constant Hessian. The first page states a claim of up to three times faster cloth simulation than the nonlinear hinge model.
  - Limits: first page read only; valid for near-inextensible deformation.
  - Verified: yes (first page read)

- **Discrete Quadratic Curvature Energies**, Wardetzky, Bergou, Harmon, Zorin, Grinspun, 2007, Computer Aided Geometric Design; project page with code
  - Link: http://www.cs.columbia.edu/cg/quadratic/
  - Kind: paper and code (a single C++ file, quadratic.cpp, computing the local and global Q matrix)
  - Licence or access: PDFs listed on the page; the page states no licence for the code, so the code cannot be ported
  - Fills: the fuller axiomatic treatment (the family of discrete isometric bending models and how the Q matrix is built); the page links three PDFs including the 2006 course-notes chapter.
  - Limits: PDFs not read; code unlicensed.
  - Verified: yes (project page opened)

- **Discrete bending forces and their Jacobians**, Tamstorf and Grinspun, 2013 (Graphical Models), preprint
  - Link: https://media.disneyanimation.com/uploads/production/publication_asset/74/asset/main_preprint.pdf
  - Kind: paper (preprint)
  - Licence or access: open preprint
  - Fills: compact closed-form Hessian of the hinge-angle bending energy for the general case; the first page says autodiff is up to 7 times slower for forces and gradients and that earlier work gave only a special case (sin squared of half the angle) or approximations. This is what the skill's Newton solvers need for hinge bending.
  - Limits: first page read; no code stated.
  - Verified: yes (first page read)

- **Stable but Responsive Cloth**, Choi and Ko, 2002, ACM TOG 21(3), 604 to 611
  - Link: https://history.siggraph.org/?p=118450
  - Kind: paper
  - Licence or access: ACM, likely paywalled; a mirror copy was empty when fetched
  - Fills: post-buckling handling in a particle model without artificial damping (per search-result descriptions).
  - Limits: not read, so the skill still holds it only as cited.
  - Verified: no (mirror returned no text; ACM not tried)

## Gap 8: Measurement standards and datasets

For standards, the numbers below are the ones I could confirm in some listing. The ISO catalogue pages returned 403 when fetched, so ISO entries are known only from search-result catalogue lines.

- **ASTM D1388-23, Stiffness of Fabrics**
  - Link: https://store.astm.org/d1388-23.html
  - Kind: standard
  - Licence or access: paid (listed at 72 US dollars)
  - Fills: bending length and flexural rigidity by the cantilever (option A) or the heart loop (option B); the scope sends nonwovens to D5732 and medical textiles to F3260.
  - Limits: the page notes that cantilever is suited to woven more than knit.
  - Verified: yes

- **ASTM textile standards index**
  - Link: https://store.astm.org/products-services/standards-and-publications/standards/textile-standards.html
  - Kind: standard (index)
  - Licence or access: standards are paid
  - Fills: numbers and titles in one place: D3776/D3776M mass per unit area; D1777 thickness; D5034 grab and D5035 strip tensile; D4964 elastic fabric tension; D6828 stiffness by blade and slot; D4032 stiffness by circular bend; D6614, D2594, D3107 stretch properties; D7507 specification for high-stretch woven apparel fabric; D3108 and D3412 yarn friction.
  - Limits: the page lists no drape or shear standards.
  - Verified: yes

- **ISO catalogue entries (not opened)**
  - Links: https://www.iso.org/standard/88393.html (ISO 9073-7:2024, bending length of nonwovens), https://www.iso.org/standard/23348.html (ISO 5084:1996, thickness), https://www.iso.org/standard/9335.html (ISO 3801:1977, mass per unit length and area of woven fabric), https://www.iso.org/standard/69489.html (ISO 20932-1:2018, fabric elasticity by strip tests; parts 2 and 3 cover multiaxial and narrow fabrics), https://www.iso.org/standard/60678.html (ISO 13935-1:2014 seam tensile strength)
  - Kind: standards
  - Licence or access: paid
  - Fills: the ISO counterparts of the ASTM list above. ISO 13934-1:2013 (tensile, strip method) and ISO 13118:2024 (biaxial cruciform test) came up in the same searches but I did not see their own pages.
  - Limits: status and scope come from search-result lines (for example the ISO site's 2025 reconfirmation of ISO 5084). Whether ISO 9073-7 or the nonwoven bending standards suit woven apparel fabric is not settled.
  - Verified: no (catalogue pages returned 403)

- **JIS L 1096, Testing methods for woven fabrics**
  - Link: https://yasuda-seiki.co.jp/en/product/fiber/cantilever/
  - Kind: standard (paid), seen only through a tester maker's page and patents
  - Licence or access: paid
  - Fills: patents cite the 45-degree cantilever stiffness method, thickness (section 8.4 in one patent) and mass per area (8.3.2 in another); the section numbers differ between editions, so check the edition before citing.
  - Limits: secondary sources only; I did not open the standard.
  - Verified: no (only the tester maker's listing seen)

- **Estimating Cloth Elasticity Parameters from Homogenized Yarn-Level Models**, Zhang, Lin, Bode, Chen, Stuyck, Larionov, 2024, arXiv 2401.15169
  - Link: https://arxiv.org/abs/2401.15169
  - Kind: paper
  - Licence or access: open on arXiv; no code or data link on the page
  - Fills: a route from yarn-level models to shell parameters (uncoupled bending and membrane energies), validated on stretch tests and drape. An alternative to measuring every parameter by instrument.
  - Limits: no data release.
  - Verified: yes (abstract page opened)

## Gap 9: GPU solvers suited to wgpu

- **Vertex Block Descent**, Chen, Liu, Yang, Yuksel, 2024, SIGGRAPH (ACM TOG 43(4))
  - Link: https://arxiv.org/html/2403.06321v1 and https://graphics.cs.utah.edu/research/projects/vbd/
  - Kind: paper plus project page
  - Licence or access: open on arXiv; project page shows a University of Utah copyright notice
  - Fills: a vertex-level Gauss-Seidel solver for implicit Euler. The first 100,000 characters of the arXiv text say: cloth uses a Saint Venant-Kirchhoff stretch model; friction follows the IPC model; contacts are penalty based (penetration is not guaranteed away); edge-edge pairs use CCD; vertices are coloured rather than elements (far fewer colours); a position buffer avoids race conditions between colours; Chebyshev acceleration is applied after each sweep and skipped for colliding vertices; stable with one iteration per step but slower on very stiff materials. A direct fit for compute shaders without CUDA.
  - Limits: the last 17,000 characters were not read; bending for cloth is not described in the part I read; no cloth-specific demo on the project page.
  - Verified: yes (arXiv text in part, project page)

- **Gaia engine**, Anka He Chen, C++
  - Link: https://github.com/AnkaChan/Gaia
  - Kind: code repository
  - Licence or access: Apache-2.0 (licence file read, "Apache License, Version 2.0"; the repository page gives "copyright 2023 Anka He Chen")
  - Fills: the authors' own VBD and XPBD solvers, mesh structure, parameter I/O and collision detectors, as a readable reference for VBD.
  - Limits: the page lists CPU libraries (TBB, Eigen, Embree) and does not say the solvers run on a GPU; tested only on Windows; examples are not cloth.
  - Verified: yes

- **Newton physics engine, Style3D and VBD solvers**
  - Link: https://newton-physics.github.io/newton/1.0.0/api/newton_solvers_style3d.html
  - Kind: code repository with documentation
  - Licence or access: Apache-2.0 (licence file read)
  - Fills: documentation of a projective-dynamics cloth solver that takes 2D panel coordinates and panel-space triangles with warp, weft and shear stiffness, bending, area stiffness, drag and lift, plus a VBD cloth solver (needs vertex colours). A good reference for the data layout of a pattern-based cloth solver.
  - Limits: the documentation page says nothing about collision or GPU backends; the underlying framework is NVIDIA Warp (CUDA), as described by a search result I did not open.
  - Verified: yes for licence and the Style3D page; VBD page not opened

- **XPBD cloth in WebGPU (jspdown/cloth)**, Harold Ozouf
  - Link: https://github.com/jspdown/cloth
  - Kind: code repository (a TypeScript project; an empty language list on the page)
  - Licence or access: MIT (licence file read, "Copyright (c) 2023 Harold Ozouf")
  - Fills: XPBD with small steps, graph-coloured parallel Gauss-Seidel, entirely on the GPU through WebGPU; the closest port target for WGSL kernels that wgpu can run.
  - Limits: collision handling is not described; it is a demo, not a garment tool.
  - Verified: yes

- **Tight-Inclusion CCD**, Wang, Ferguson, Schneider, Jiang, Attene, Panozzo, 2021
  - Link: https://github.com/Continuous-Collision-Detection/Tight-Inclusion
  - Kind: code repository
  - Licence or access: MIT (licence file read, "Copyright (c) 2020 Bolun Wang, Zachary Ferguson, Teseo Schneider, Xin Jiang, Marco Attene, and Daniele Panozzo")
  - Fills: conservative vertex-face and edge-edge CCD with a minimum-separation option: a false result means no collision, a true result may be a false alarm only within a stated distance. A good algorithm to port into a compute shader.
  - Limits: C++ and CPU; not GPU code; I did not check the speed.
  - Verified: yes

- **XRTailor**, OpenXRLab
  - Link: https://github.com/OpenXRLab/xrtailor
  - Kind: code repository
  - Licence or access: Apache-2.0 per the repository page; third-party licences in a docs folder
  - Fills: a CUDA cloth engine (position-based, per the topics and references) with obstacle, environment and self collision, SMPL body support and a GUI; shows how a position-based GPU cloth pipeline is organised.
  - Limits: CUDA only; it works with SMPL bodies, whose own licence restricts commercial use (see Gap 10); licence file itself not fetched.
  - Verified: yes for the repository page; licence file not read

- **Houdini-VBD**, MysteryPancake
  - Link: https://github.com/MysteryPancake/Houdini-VBD
  - Kind: code repository
  - Licence or access: MIT per the repository page
  - Fills: an OpenCL port of VBD and augmented VBD with spring, joint and neo-Hookean terms.
  - Limits: the README warns that collisions are very buggy and gives no cloth energy; useful only as a small kernel reference.
  - Verified: yes (page opened; licence file not fetched)

Lan 2022, Mil2 and libuipc are listed under Gap 5; they also belong here.

## Gap 10: Open-source garment code, datasets and body models

- **GarmentCode and GarmentCodeData**: see Gap 2 (MIT code). The dataset page at the ETH research collection (https://www.research-collection.ethz.ch/entities/researchdata/d9df8fe3-2add-49a2-bb58-21750ca7970c) returned a server error, so the dataset's licence is unverified.
- **ppf-contact-solver** (Apache-2.0, Rust core; Blender add-on GPL-3.0-or-later) and **libuipc** (Apache-2.0): see Gap 5. Their licence terms allow use alongside GPL-3.0 code; check each file's header before copying.

- **Anny body model**, NAVER LABS Europe, 2025
  - Link: https://github.com/naver/anny (description page: https://europe.naverlabs.com/blog/anny-a-free-to-use-3d-human-parametric-model-for-all-ages/)
  - Kind: code and model
  - Licence or access: Apache-2.0 (licence file read: "Anny, Copyright (C) 2025 NAVER Corporation... files ... are licensed under the Apache License"). The blog says no registration or gated download.
  - Fills: a parametric body for all ages with sliders (age, height, weight, muscle) driven by 564 blendshapes, a MakeHuman base mesh of over 13,000 vertices, and a 163-bone skeleton with skinning. A commercial-safe substitute for the non-commercial research body model.
  - Limits: the licence file may cover only a subdirectory ("the files within this subdirectory"); I did not check the licence of the model assets and of the MakeHuman-derived data separately.
  - Verified: yes (blog and licence file)

- **MHR (Momentum Human Rig)**, Meta, 2025, arXiv 2511.15586
  - Link: https://github.com/facebookresearch/MHR (project page https://facebookresearch.github.io/MHR)
  - Kind: code and model
  - Licence or access: Apache-2.0 (licence file read). The project page itself states no licence. Search results say the separate SAM 3D Body model, which outputs MHR, has its own licence; I did not verify the licence of the downloadable model assets.
  - Fills: a skeleton and shape model with linear and non-linear pose correctives, a second permissively licensed body option.
  - Limits: I did not see the shape parameters or level-of-detail meshes described on the page; asset terms unverified.
  - Verified: yes for licence file and project page; asset terms no

- **MakeHuman and MPFB2 assets**
  - Link: https://static.makehumancommunity.org/about/license.html
  - Kind: documentation of licence
  - Licence or access: the page says core assets are shared under CC0; MPFB's code is GPL and MakeHuman's code is AGPL
  - Fills: CC0 base meshes and morph targets that can feed a body generator.
  - Limits: the page does not say how exported characters are licensed, and a search result noted that this was disputed in forums, so check the current licence text before relying on it.
  - Verified: yes (page opened)

- **SMPL (restriction notice)**
  - Link: https://smpl.is.tue.mpg.de/
  - Kind: licence notice
  - Licence or access: search-result summaries state commercial use needs a paid licence; I did not open the page
  - Fills: confirms the brief's statement that the common body model is non-commercial; a project that depends on SMPL (for example XRTailor's SMPL support, or training data made with it) inherits that restriction.
  - Verified: no (not opened)

- **ARCSim**, University of California, Berkeley
  - Link: https://graphics.berkeley.edu/resources/ARCSim/index.html
  - Kind: code repository
  - Licence or access: a search-result summary says it is free only for non-profit use; the page itself failed to open because of a certificate error
  - Fills: the adaptive remeshing simulator behind Narain 2012; a warning rather than a source, because non-profit-only terms are not compatible with GPL-3.0 and so the code cannot be ported.
  - Verified: no

- **Sewing-pattern datasets and estimators (Sewformer, NeuralTailor)**
  - Links: https://sewformer.github.io and https://github.com/maria-korosteleva/Garment-Pattern-Estimation
  - Kind: dataset and code
  - Licence or access: not verified; a search summary shows only the papers' CC BY 4.0 notice, which covers the papers
  - Verified: no (not opened)

## Gap 11: Garment-specific features

This gap has thin sources. I did not search specifically for buttons and zippers as simulation constraints beyond one query, and I did not search for fit maps (strain, stress, pressure, distance-to-body visualisation) beyond the pressure items below.

- **A Taxonomy of Pressure Sensors for Compression Garment Development**, Schauss and Hayman, 2025, Sensors 25(14), article 4445
  - Link: https://pmc.ncbi.nlm.nih.gov/articles/PMC12298110
  - Kind: review paper
  - Licence or access: open access, CC BY 4.0 (stated on the page)
  - Fills: a map of piezoresistive, capacitive and pneumatic sensors for garment-to-body pressure, with metrics (accuracy, linearity, hysteresis, drift) and a definition of static loading; it notes that testing protocols vary a lot and that long static tests are rare.
  - Limits: about 100,000 of 129,000 characters read; it does not mention simulation or validation of simulation, and gives no standard interface-pressure method.
  - Verified: yes

- **Bending properties of a lightweight suiting fabric as affected by a fusible and a nonfusible interfacing**, L. M. Williams, 1987, master's thesis, Virginia Tech
  - Link: https://vtechworks.lib.vt.edu/handle/10919/80082
  - Kind: thesis
  - Licence or access: free PDF; the page states no licence
  - Fills: measured flexural rigidity, crease recovery and seam head size of a suiting fabric alone and with interfacing, giving data to check a bonded-layer model. A search-result summary adds that a double layer can bend 10 to 12 times more stiffly than one layer; I did not read that in the thesis.
  - Limits: 1987 data on one fabric; not a simulation source.
  - Verified: yes for the catalogue page; thesis text not read

- **Numerical model of pressure from elastic compression bands on a compressible limb analogue**, 2020
  - Link: https://ro.uow.edu.au/test2021/11111
  - Kind: paper
  - Licence or access: unknown
  - Fills: per a search-result summary, compares measured pressure with the Young-Laplace formula, an analytical model and FEM; FEM was closer. This is the nearest thing found to validating garment pressure against measurement.
  - Limits: description only; a limb analogue, not a body.
  - Verified: no (server returned 403)

- **Multi-layer garment physics (vendor blog) and Browzwear puffy-fabric help**
  - Links: https://www.style3d.com/blog/?p=16666 and https://help.browzwear.com/hc/en-us/articles/4921554794649
  - Kind: documentation
  - Licence or access: web pages
  - Fills: describes how commercial tools model quilting lines and baffle wall height, and the need for inner layers to slide without fusing. Product descriptions, not validated research.
  - Verified: no (seen in search results only)

- **Deferred warping (RWTH Aachen, 2016)**: https://animation.rwth-aachen.de/media/papers/2016-CGA-Deferred_Warping.pdf. A search snippet says it frames attachments as a point (button), a curve (seam) and an area (patch). The file was over the size limit of the fetch tool, so this is unverified.

## Gap 12: Pattern mesh generation

- **Spade**, Stoeoef, Rust
  - Link: https://github.com/Stoeoef/spade
  - Kind: code repository (Rust crate)
  - Licence or access: dual Apache-2.0 or MIT (repository page; the MIT licence file read, "Copyright (c) 2017 The Spade Developers")
  - Fills: 2D constrained Delaunay triangulation and Delaunay refinement with exact predicates. The page says it uses a precise calculation kernel by default. It is a native Rust way to mesh pattern pieces with internal constraint lines.
  - Limits: the page does not say explicitly that it is 2D only (all listed features are 2D); no sizing field for graded meshes was checked.
  - Verified: yes

- **CDT (C++)**, artem-ogre
  - Link: https://github.com/artem-ogre/CDT
  - Kind: code repository
  - Licence or access: MPL-2.0 (repository page); bundled files carry other licences (predicates under BSD-3-Clause, one header under Apache-2.0 with the LLVM exception). Licence file not fetched.
  - Fills: constrained and conforming Delaunay triangulation, edge insertion, refinement by minimum angle or maximum area, hole removal and super-triangle removal.
  - Limits: C++; MPL-2.0 is file-level copyleft, so ported code stays in MPL files.
  - Verified: yes for the page; licence file not read

- **Revamping the Cloth Tailoring Pipeline at Pixar**, Waggoner and de Goes, 2022, SIGGRAPH talk
  - Link: https://research.pixar.com/docs/2022.SiggraphTalks.WG.pdf
  - Kind: talk (2 pages)
  - Licence or access: open PDF with an ACM notice
  - Fills: production workflow: artists work on a low-resolution quad-dominant mesh; a new remeshing tool produces a triangulated simulation mesh with adaptive resolution that follows edge constraints, and a quadrangulated subdivision surface for rendering; it also transfers attributes (UV shells, crease edges, vertex weights) between mesh versions.
  - Limits: two pages and no algorithm detail or code; not about pattern pieces from flat drafting.
  - Verified: yes (first page read)

- **Variational r-Adaptive Cloth Simulation**, Wen, Chen, Barbic, Kaufman, arXiv 2608.17833
  - Link: https://arxiv.org/abs/2608.17833
  - Kind: paper
  - Licence or access: open on arXiv; no code link on the page
  - Fills: moves vertices (rather than changing connectivity) to concentrate resolution during simulation with frictional contact; adds a regulariser against poor minima and element collapse and a faster solver (reported 3 to 6 times faster than prior trust-region methods).
  - Limits: it keeps vertex count fixed (my inference from the abstract), so it is not topology-changing remeshing; no code.
  - Verified: yes (abstract page opened)

## Not found

- **Dressing:** no source for ramped seam closing (gradually pulling seams together) or for re-posing a dressed avatar by retargeting, beyond the Wolff code and the Bolt flow. I did not find an open implementation of initial placement by arrangement points or bounding cylinders; only patents describe it.
- **Layer-order inference:** no paper or code that infers layer order automatically from geometry or from the pattern. The sources I found (Buffet 2019 and others in the skill, Bolt, a distance-to-body patent) assume or fix the order.
- **Friction:** no fabric-on-fabric or fabric-on-skin friction standard; no cloth-simulation paper with speed, load and wet friction in a solver-ready form. Search results gave skin-textile coefficients ranging from about 0.27 to 0.71 and a moisture factor of about 1.5 to 7 over dry values, but those came from search summaries of papers I did not open, so I do not list them as candidates.
- **Fabric measurement:** no open dataset of per-fabric measured parameters beyond what the skill already has; no ISO standard for fabric shear found (KES-FB1 is a method, not a standard, in the search results). The ISO pages could not be opened.
- **Sewing order, shirring and elastic bands, buttons and zippers as constraints, pins and tack points, pressing and creasing, down-filled chambers:** only vendor help pages and one search snippet; no research source worth adding. I did not run dedicated searches for pins and tack points, fit maps or crease pressing.
- **Quad-dominant meshing for cloth:** no open code found; the only source is the Pixar talk (quad input, triangle simulation mesh). One search result (Schweickart and Zhai, bilinear elements for quads) was not opened.
- **Wgpu or Rust cloth code with CCD:** none. The closest Rust code is ppf-contact-solver (its backends are not wgpu); the closest WGSL code is jspdown/cloth (no collision).

## Open questions for the brief

- Patents are not listed as candidates. A patent grants no code licence and its claims could constrain a GPL project, so none is used as a source.
- Is a paper only accepted when a licence is stated, or are papers without code still wanted? Several useful items (Mil2, StiffGIPC, Bolt, Wang and Tang) have no code.
- Do you want the ISO entries confirmed through another route (for example a national standards body page), since the ISO site blocked the fetch tool?

## Decisions

- I proposed no source already in the skill's provenance list, but I cited ContourCraft once to document the layer-order gap.
- I treated a licence as stated only when I fetched the repository's raw licence file (read its first lines) or, where marked, took the repository page; entries marked "page" only are not fully confirmed.
- I listed unverified items (marked "Verified: no") where they are the only known source for a named gap, so the skill's owner can decide.
- I counted ASTM's AI-use notice as a restriction on my use of content, so I took only standard numbers and titles from its index page.
- I used the saved PDF text only for papers whose first pages I could read; where a PDF was unreadable by the fetch tool, I read its first pages as images instead.
- I kept the SMPL notice as unverified because I did not open its page.
