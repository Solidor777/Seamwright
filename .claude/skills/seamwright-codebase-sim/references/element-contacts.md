# Element contacts

Each Newton iteration finds again, from its own positions, a contact at the deepest point of every mesh edge and triangle against every solid (not the floor), in `Solver::element_contacts`; `assemble` and the line search use them. Vertex i takes the weight w_i of the point's force and the block (i, j) the weight w_i w_j of its block. The shortcut that skips a search (`is_deepest_toward`) holds because every `SolidShape` is convex; a solid that is not convex needs the search everywhere. The triangle search (Frank-Wolfe, 12 steps) can stop short of a deepest point on a triangle's edge, which the edge contact holds, and cannot find a minimum behind a kink of the distance inside a solid (the cone's axis).

