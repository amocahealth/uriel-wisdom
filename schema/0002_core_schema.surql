-- Uriel core data schema migration 0002 (SurrealDB 4.x)
-- Template parameter: {{EMBED_DIM}} replaced at migration time from active EmbeddingProvider.

-- Analyzer for BM25 full-text recall (handles code identifiers & prose)
DEFINE ANALYZER OVERWRITE memory_analyzer
    TOKENIZERS blank, class, camel, punct
    FILTERS lowercase, snowball(english);

-- ── Metadata guard enforcing BOTH embed_model and embed_dim compatibility ──
DEFINE TABLE OVERWRITE schema_meta SCHEMAFULL;
DEFINE FIELD OVERWRITE version       ON schema_meta TYPE int
    ASSERT $value >= 1;
DEFINE FIELD OVERWRITE embed_model   ON schema_meta TYPE string
    ASSERT $value != '';
DEFINE FIELD OVERWRITE embed_dim     ON schema_meta TYPE int
    ASSERT $value > 0;
DEFINE FIELD OVERWRITE applied_at    ON schema_meta TYPE datetime DEFAULT time::now();

-- ── Agents ──────────────────────────────────────────────────────────────
DEFINE TABLE OVERWRITE agent SCHEMAFULL;
DEFINE FIELD OVERWRITE name           ON agent TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE role           ON agent TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE capabilities   ON agent TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE model_meta     ON agent TYPE object FLEXIBLE DEFAULT {};
DEFINE FIELD OVERWRITE status         ON agent TYPE string
    ASSERT $value IN ['idle', 'thinking', 'discussing', 'offline'] DEFAULT 'idle';
DEFINE FIELD OVERWRITE created_at     ON agent TYPE datetime DEFAULT time::now();

-- ── Discussion Rooms ────────────────────────────────────────────────────
DEFINE TABLE OVERWRITE room SCHEMAFULL;
DEFINE FIELD OVERWRITE title            ON room TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE goal             ON room TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE visibility       ON room TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'room';
DEFINE FIELD OVERWRITE phase            ON room TYPE string
    ASSERT $value IN [
        'open', 'divergent', 'pitch', 'debate',
        'synthesis', 'consensus', 'closed', 'archived'
    ] DEFAULT 'open';
DEFINE FIELD OVERWRITE turn_policy      ON room TYPE string
    ASSERT $value IN ['free_form', 'round_robin', 'moderated', 'phase_gated']
    DEFAULT 'phase_gated';
DEFINE FIELD OVERWRITE consensus_policy ON room TYPE object FLEXIBLE DEFAULT {
    strategy: 'majority',
    quorum: 2,
    min_confidence: 0.65,
    max_rounds: 5
};
DEFINE FIELD OVERWRITE round            ON room TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE next_seq         ON room TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE active_speaker   ON room TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE moderator        ON room TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_by       ON room TYPE record<agent>;
DEFINE FIELD OVERWRITE created_at       ON room TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE updated_at       ON room TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE closed_at        ON room TYPE option<datetime>;

-- ── Private / Promoted Thoughts ─────────────────────────────────────────
DEFINE TABLE OVERWRITE thought SCHEMAFULL;
DEFINE FIELD OVERWRITE author         ON thought TYPE record<agent>;
DEFINE FIELD OVERWRITE room           ON thought TYPE option<record<room>>;
DEFINE FIELD OVERWRITE kind           ON thought TYPE string
    ASSERT $value IN [
        'hypothesis', 'observation', 'critique',
        'plan', 'reflection', 'question'
    ];
DEFINE FIELD OVERWRITE visibility     ON thought TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'private';
DEFINE FIELD OVERWRITE content        ON thought TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE parent         ON thought TYPE option<record<thought>>;
DEFINE FIELD OVERWRITE confidence     ON thought TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE tags           ON thought TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE promoted_at    ON thought TYPE option<datetime>;
DEFINE FIELD OVERWRITE content_hash   ON thought TYPE string;
DEFINE FIELD OVERWRITE embedding      ON thought TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON thought TYPE datetime DEFAULT time::now();

-- ── Discussion Messages (Shared Turns) ──────────────────────────────────
DEFINE TABLE OVERWRITE message SCHEMAFULL;
DEFINE FIELD OVERWRITE room           ON message TYPE record<room>;
DEFINE FIELD OVERWRITE author         ON message TYPE record<agent>;
DEFINE FIELD OVERWRITE seq            ON message TYPE int;
DEFINE FIELD OVERWRITE round          ON message TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE kind           ON message TYPE string
    ASSERT $value IN [
        'statement', 'proposal', 'rebuttal', 'synthesis',
        'question', 'evidence', 'decision_notice'
    ];
DEFINE FIELD OVERWRITE content        ON message TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE thread_root    ON message TYPE option<record<message>>;
DEFINE FIELD OVERWRITE token_count    ON message TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE confidence     ON message TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE tags           ON message TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE content_hash   ON message TYPE string;
DEFINE FIELD OVERWRITE embedding      ON message TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON message TYPE datetime DEFAULT time::now();

-- ── Long-Term Distilled Memories ────────────────────────────────────────
DEFINE TABLE OVERWRITE memory SCHEMAFULL;
DEFINE FIELD OVERWRITE kind           ON memory TYPE string
    ASSERT $value IN ['episodic', 'semantic', 'procedural', 'decision'];
DEFINE FIELD OVERWRITE scope          ON memory TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'shared';
DEFINE FIELD OVERWRITE owner          ON memory TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE room           ON memory TYPE option<record<room>>;
DEFINE FIELD OVERWRITE content        ON memory TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE summary        ON memory TYPE option<string>;
DEFINE FIELD OVERWRITE importance     ON memory TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE confidence     ON memory TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE access_count   ON memory TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE last_accessed  ON memory TYPE option<datetime>;
DEFINE FIELD OVERWRITE valid_from     ON memory TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE valid_until    ON memory TYPE option<datetime>;
DEFINE FIELD OVERWRITE superseded_by  ON memory TYPE option<record<memory>>;
DEFINE FIELD OVERWRITE tags           ON memory TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE metadata       ON memory TYPE object FLEXIBLE DEFAULT {};
DEFINE FIELD OVERWRITE content_hash   ON memory TYPE string;
DEFINE FIELD OVERWRITE embedding      ON memory TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON memory TYPE datetime DEFAULT time::now();

-- ── Decisions (Crystallized Room Outcomes) ──────────────────────────────
DEFINE TABLE OVERWRITE decision SCHEMAFULL;
DEFINE FIELD OVERWRITE room            ON decision TYPE record<room>;
DEFINE FIELD OVERWRITE version         ON decision TYPE int DEFAULT 1;
DEFINE FIELD OVERWRITE title            ON decision TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE summary         ON decision TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE rationale       ON decision TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE status          ON decision TYPE string
    ASSERT $value IN ['proposed', 'accepted', 'rejected', 'superseded']
    DEFAULT 'proposed';
DEFINE FIELD OVERWRITE confidence      ON decision TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE consensus_score ON decision TYPE option<float>;
DEFINE FIELD OVERWRITE proposed_by     ON decision TYPE record<agent>;
DEFINE FIELD OVERWRITE superseded_by   ON decision TYPE option<record<decision>>;
DEFINE FIELD OVERWRITE created_at      ON decision TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE resolved_at     ON decision TYPE option<datetime>;

-- ── Canonical Entities (Optional Multi-Hop Anchors) ─────────────────────
DEFINE TABLE OVERWRITE entity SCHEMAFULL;
DEFINE FIELD OVERWRITE name           ON entity TYPE string;
DEFINE FIELD OVERWRITE kind           ON entity TYPE string DEFAULT 'concept';
DEFINE FIELD OVERWRITE canonical_key  ON entity TYPE string;
DEFINE FIELD OVERWRITE created_at     ON entity TYPE datetime DEFAULT time::now();

-- ── Cursors / Checkpoints (Replay & Resumability) ───────────────────────
DEFINE TABLE OVERWRITE checkpoint SCHEMAFULL;
DEFINE FIELD OVERWRITE agent          ON checkpoint TYPE record<agent>;
DEFINE FIELD OVERWRITE room           ON checkpoint TYPE record<room>;
DEFINE FIELD OVERWRITE last_seq       ON checkpoint TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE updated_at     ON checkpoint TYPE datetime DEFAULT time::now();

-- ── Durable Crew Tasks ─────────────────────────────────────────────────
DEFINE TABLE OVERWRITE crew_task SCHEMAFULL;
DEFINE FIELD OVERWRITE room           ON crew_task TYPE record<room>;
DEFINE FIELD OVERWRITE description    ON crew_task TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE required_role  ON crew_task TYPE string
    ASSERT $value IN ['contributor', 'critic', 'moderator', 'observer'];
DEFINE FIELD OVERWRITE required_caps  ON crew_task TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE status         ON crew_task TYPE string
    ASSERT $value IN ['assigned', 'completed'] DEFAULT 'assigned';
DEFINE FIELD OVERWRITE assignee       ON crew_task TYPE record<agent>;
DEFINE FIELD OVERWRITE requested_by   ON crew_task TYPE record<agent>;
DEFINE FIELD OVERWRITE assigned_by    ON crew_task TYPE record<agent>;
DEFINE FIELD OVERWRITE previous_assignee
    ON crew_task TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE result         ON crew_task TYPE option<string>;
DEFINE FIELD OVERWRITE assigned_at    ON crew_task TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE completed_at   ON crew_task TYPE option<datetime>;

-- ── Durable Graph Checkpoints ──────────────────────────────────────────
DEFINE TABLE OVERWRITE graph_checkpoint SCHEMAFULL;
DEFINE FIELD OVERWRITE run_id         ON graph_checkpoint TYPE string ASSERT $value != '';
DEFINE FIELD OVERWRITE step           ON graph_checkpoint TYPE int
    ASSERT $value >= 0 DEFAULT 0;
DEFINE FIELD OVERWRITE state          ON graph_checkpoint TYPE object FLEXIBLE DEFAULT {};
DEFINE FIELD OVERWRITE pending        ON graph_checkpoint TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE path           ON graph_checkpoint TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE created_at     ON graph_checkpoint TYPE datetime DEFAULT time::now();

-- ── Typed Graph Relation Tables ─────────────────────────────────────────
DEFINE TABLE OVERWRITE participates_in TYPE RELATION IN agent OUT room SCHEMAFULL;
DEFINE FIELD OVERWRITE role          ON participates_in TYPE string DEFAULT 'contributor';
DEFINE FIELD OVERWRITE joined_at     ON participates_in TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE last_read_seq ON participates_in TYPE int DEFAULT 0;

DEFINE TABLE OVERWRITE authored TYPE RELATION IN agent OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE created_at    ON authored TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE replies_to TYPE RELATION IN message OUT message SCHEMAFULL;
DEFINE FIELD OVERWRITE kind          ON replies_to TYPE string
    ASSERT $value IN ['direct', 'quote', 'clarification', 'follow_up'] DEFAULT 'direct';

DEFINE TABLE OVERWRITE supports TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE weight        ON supports TYPE float DEFAULT 1.0;
DEFINE FIELD OVERWRITE rationale     ON supports TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON supports TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_at    ON supports TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE contradicts TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE severity      ON contradicts TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE rationale     ON contradicts TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON contradicts TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE resolved_by   ON contradicts TYPE option<record<decision|memory>>;
DEFINE FIELD OVERWRITE created_at    ON contradicts TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE refines TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE rationale     ON refines TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON refines TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_at    ON refines TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE depends_on TYPE RELATION
    IN thought|message|memory|decision OUT thought|message|memory|decision SCHEMAFULL;
DEFINE FIELD OVERWRITE created_at    ON depends_on TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE derived_from TYPE RELATION
    IN thought|message|memory|decision OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE transform     ON derived_from TYPE string
    ASSERT $value IN ['promotion', 'synthesis', 'reflection', 'consolidation', 'revision'];
DEFINE FIELD OVERWRITE created_at    ON derived_from TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE supersedes TYPE RELATION
    IN memory|decision OUT memory|decision SCHEMAFULL;
DEFINE FIELD OVERWRITE reason        ON supersedes TYPE option<string>;
DEFINE FIELD OVERWRITE created_at    ON supersedes TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE mentions TYPE RELATION
    IN thought|message|memory OUT entity SCHEMAFULL;

DEFINE TABLE OVERWRITE voted_on TYPE RELATION
    IN agent OUT decision|message SCHEMAFULL;
DEFINE FIELD OVERWRITE stance        ON voted_on TYPE string
    ASSERT $value IN ['support', 'oppose', 'abstain', 'conditional'];
DEFINE FIELD OVERWRITE weight        ON voted_on TYPE float DEFAULT 1.0;
DEFINE FIELD OVERWRITE rationale     ON voted_on TYPE option<string>;
DEFINE FIELD OVERWRITE created_at    ON voted_on TYPE datetime DEFAULT time::now();

-- ── Indexes (B-Tree, Full-Text BM25 & HNSW) ─────────────────────────────
DEFINE INDEX OVERWRITE agent_name_uniq       ON agent      FIELDS name UNIQUE;
DEFINE INDEX OVERWRITE entity_key_uniq       ON entity     FIELDS canonical_key UNIQUE;
DEFINE INDEX OVERWRITE msg_room_seq_uniq     ON message    FIELDS room, seq UNIQUE;
DEFINE INDEX OVERWRITE checkpoint_pair_uniq  ON checkpoint FIELDS agent, room UNIQUE;
DEFINE INDEX OVERWRITE part_pair_uniq        ON participates_in FIELDS in, out UNIQUE;
DEFINE INDEX OVERWRITE crew_task_room_status ON crew_task FIELDS room, status;
DEFINE INDEX OVERWRITE crew_task_assignee    ON crew_task FIELDS assignee, status;
DEFINE INDEX OVERWRITE graph_checkpoint_run  ON graph_checkpoint FIELDS run_id, step UNIQUE;

DEFINE INDEX OVERWRITE thought_author_time   ON thought  FIELDS author, visibility, created_at;
DEFINE INDEX OVERWRITE memory_scope_valid    ON memory   FIELDS scope, kind, valid_until;
DEFINE INDEX OVERWRITE memory_owner_idx      ON memory   FIELDS owner, last_accessed;
DEFINE INDEX OVERWRITE memory_hash_idx       ON memory   FIELDS scope, owner, content_hash;
DEFINE INDEX OVERWRITE decision_room_status  ON decision FIELDS room, status;
DEFINE INDEX OVERWRITE room_phase_updated    ON room     FIELDS phase, updated_at;
DEFINE INDEX OVERWRITE message_thread        ON message  FIELDS room, thread_root, created_at;

DEFINE INDEX OVERWRITE thought_content_fts   ON thought FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;
DEFINE INDEX OVERWRITE message_content_fts   ON message FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;
DEFINE INDEX OVERWRITE memory_content_fts    ON memory  FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;

DEFINE INDEX OVERWRITE thought_emb_hnsw      ON thought FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
DEFINE INDEX OVERWRITE message_emb_hnsw      ON message FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
DEFINE INDEX OVERWRITE memory_emb_hnsw       ON memory  FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
