#pragma once

#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>

typedef unsigned char z3_native_byte;
typedef unsigned int z3_native_u32;

uint32_t z3_native_string_count(const z3_native_byte *data, size_t len);
size_t z3_native_string_copy(const z3_native_byte *data,
                             size_t len,
                             uint32_t index,
                             z3_native_byte *output,
                             size_t output_len);
uint32_t z3_native_gxl_record_count(const z3_native_byte *data, size_t len);
size_t z3_native_gxl_field_copy(const z3_native_byte *data,
                                size_t len,
                                uint32_t record_index,
                                size_t field_offset,
                                size_t field_len,
                                z3_native_byte *output,
                                size_t output_len);
typedef struct z3_native_pzd z3_native_pzd;
z3_native_pzd *z3_native_pzd_create(const z3_native_byte *data, size_t len);
void z3_native_pzd_destroy(z3_native_pzd *resource);
uint32_t z3_native_pzd_count(const z3_native_pzd *resource);
const z3_native_byte *z3_native_pzd_pixels(const z3_native_pzd *resource, uint32_t index,
                                          uint32_t *width, uint32_t *height, size_t *length);
bool z3_native_pzd_frame_info(const z3_native_byte *data,
                              size_t len,
                              uint32_t frame_index,
                              uint32_t *width,
                              uint32_t *height);
size_t z3_native_pzd_frame_rgba(const z3_native_byte *data,
                                size_t len,
                                uint32_t frame_index,
                                z3_native_byte *output,
                                size_t output_len);

typedef struct {
    unsigned short image_index;
    short dx;
    short dy;
} z3_native_pza_entry_t;

typedef struct z3_native_animation z3_native_animation;
z3_native_animation *z3_native_pzx_animation_create(const z3_native_byte *data, size_t len, uint32_t tick_ms);
z3_native_animation *z3_native_animation_create(const z3_native_byte *data, size_t len, uint32_t tick_ms);
void z3_native_animation_destroy(z3_native_animation *player);
bool z3_native_animation_select(z3_native_animation *player, uint32_t action);
void z3_native_animation_advance(z3_native_animation *player, uint32_t elapsed_ms);
bool z3_native_animation_select_playback(z3_native_animation *player, uint32_t action, bool looping);
bool z3_native_animation_entry(const z3_native_animation *player, z3_native_pza_entry_t *output);
bool z3_native_animation_entry_at(const z3_native_animation *player, uint32_t action, uint32_t frame, z3_native_pza_entry_t *output);

typedef struct z3_native_pzf z3_native_pzf;
typedef struct {
    uint16_t image_index;
    int16_t dx;
    int16_t dy;
    uint16_t effect_count;
} z3_native_pzf_piece_t;
z3_native_pzf *z3_native_pzf_create(const z3_native_byte *data, size_t len);
void z3_native_pzf_destroy(z3_native_pzf *resource);
z3_native_pzf *z3_native_pzx_layout_create(const z3_native_byte *data, size_t len);
bool z3_native_pzx_action_entry(const z3_native_byte *data, size_t len, uint32_t action, z3_native_pza_entry_t *output);
uint8_t z3_native_pzf_depth(const z3_native_pzf *resource, uint32_t frame);
uint32_t z3_native_player_layer_rank(uint8_t head_depth, uint8_t weapon_depth, uint8_t hand_depth, uint8_t layer);
uint32_t z3_native_pzf_piece_count(const z3_native_pzf *resource, uint32_t frame);
uint32_t z3_native_pzf_frame_count(const z3_native_pzf *resource);
bool z3_native_pzf_piece(const z3_native_pzf *resource, uint32_t frame,
                         uint32_t piece, z3_native_pzf_piece_t *output);
bool z3_native_pzf_effect(const z3_native_pzf *resource, uint32_t frame,
                          uint32_t piece, uint32_t effect, uint8_t *opcode,
                          uint32_t *payload, bool *has_payload);
uint32_t z3_native_pza_action_count(const z3_native_byte *data, size_t len);
uint32_t z3_native_pza_entry_count(const z3_native_byte *data,
                                   size_t len,
                                   uint32_t action_index);
bool z3_native_pza_entry(const z3_native_byte *data,
                         size_t len,
                         uint32_t action_index,
                         uint32_t entry_index,
                         z3_native_pza_entry_t *entry);
bool z3_native_pzx_frame_info(const z3_native_byte *data,
                              size_t len,
                              uint32_t frame_index,
                              uint32_t *width,
                              uint32_t *height);
uint32_t z3_native_pzx_frame_count(const z3_native_byte *data, size_t len);
size_t z3_native_pzx_frame_rgba(const z3_native_byte *data,
                                size_t len,
                                uint32_t frame_index,
                                z3_native_byte *output,
                                size_t output_len);
size_t z3_native_pzx_palette_frame_rgba(const z3_native_byte *data,
                                       size_t len,
                                       const z3_native_byte *mpl_data,
                                       size_t mpl_len,
                                       uint32_t variant,
                                       uint32_t frame_index,
                                       z3_native_byte *output,
                                       size_t output_len);
size_t z3_native_map_rgba(const z3_native_byte *pzx_data,
                          size_t pzx_len,
                          const z3_native_byte *map_data,
                          size_t map_len,
                          z3_native_byte *output,
                          size_t output_len,
                          uint32_t *width,
                          uint32_t *height);
size_t z3_native_map_composite_rgba(const z3_native_byte *background_pzx_data,
                                    size_t background_pzx_len,
                                    const z3_native_byte *background_map_data,
                                    size_t background_map_len,
                                    const z3_native_byte *foreground_pzx_data,
                                    size_t foreground_pzx_len,
                                    const z3_native_byte *foreground_map_data,
                                    size_t foreground_map_len,
                                    z3_native_byte *output,
                                    size_t output_len,
                                    uint32_t *width,
                                    uint32_t *height);
bool z3_native_map_tileset_id(const z3_native_byte *map_data,
                              size_t map_len,
                              uint32_t *out_tileset_id);

typedef struct z3_native_script_vm z3_native_script_vm;

z3_native_script_vm *z3_native_script_vm_create(const z3_native_byte *data,
                                                 size_t len);
void z3_native_script_vm_destroy(z3_native_script_vm *vm);
bool z3_native_script_vm_step(z3_native_script_vm *vm,
                              float seconds,
                              uint32_t *program_counter);
bool z3_native_script_vm_skip_able(z3_native_script_vm *vm);
bool z3_native_script_vm_skip(z3_native_script_vm *vm, uint32_t label);

typedef struct z3_native_game_state z3_native_game_state;

typedef struct {
    z3_native_u32 screen;
    float player_x;
    float player_y;
    z3_native_u32 attack_active;
} z3_native_game_snapshot_t;

z3_native_game_state *z3_native_game_create(void);
void z3_native_game_destroy(z3_native_game_state *state);
void z3_native_game_show_title(z3_native_game_state *state);
void z3_native_game_show_menu(z3_native_game_state *state);
void z3_native_game_begin_intro(z3_native_game_state *state);
void z3_native_game_start_new(z3_native_game_state *state);
void z3_native_game_set_input(z3_native_game_state *state, float x, float y);
void z3_native_game_attack(z3_native_game_state *state);
void z3_native_game_set_world_size(z3_native_game_state *state, float width, float height);
void z3_native_game_tick(z3_native_game_state *state, float seconds);
bool z3_native_game_snapshot(const z3_native_game_state *state,
                             z3_native_game_snapshot_t *snapshot);
size_t z3_native_game_save_size(void);
size_t z3_native_game_save(const z3_native_game_state *state,
                           z3_native_byte *output,
                           size_t output_len);
bool z3_native_game_load(z3_native_game_state *state,
                         const z3_native_byte *data,
                         size_t data_len);

typedef struct z3_native_engine z3_native_engine;
typedef struct { uint8_t item[28]; int32_t slot; } z3_native_title_item_grant_t;
typedef enum { Z3_TITLE_GRANT_UNSUPPORTED = 0, Z3_TITLE_GRANT_INSERTED = 1, Z3_TITLE_GRANT_FULL = 2 } z3_native_title_grant_status_t;
bool z3_native_engine_quest_ready_feedback(z3_native_engine *engine);
bool z3_native_engine_title_rewards_supported(const z3_native_engine *engine);
uint32_t z3_native_engine_grant_title_reward(z3_native_engine *engine, int16_t item_id, int32_t quality, z3_native_title_item_grant_t *output);
typedef struct {
    uint32_t experience;
    int32_t meter;
    uint8_t level, active, rune_kind, selected_stat;
    uint16_t base_stats[4], limit_stats[4];
} z3_native_fairy_progression_t;
bool z3_native_engine_fairy_progression(const z3_native_engine *engine, z3_native_fairy_progression_t *output);
typedef struct z3_native_title_presentation z3_native_title_presentation;
enum {
    Z3_TITLE_CALLBACK_ACCEPTED = 1,
    Z3_TITLE_CALLBACK_CLEAR_ALL = 2,
    Z3_TITLE_CALLBACK_UNPAUSE = 4,
    Z3_TITLE_CALLBACK_RESTORE_CONTROLLER = 8
};
z3_native_title_presentation *z3_native_title_presentation_create(void);
void z3_native_title_presentation_destroy(z3_native_title_presentation *state);
void z3_native_title_presentation_present(z3_native_title_presentation *state);
void z3_native_title_presentation_update(z3_native_title_presentation *state);
uint32_t z3_native_title_presentation_lockout(const z3_native_title_presentation *state);
uint32_t z3_native_title_presentation_callback(const z3_native_title_presentation *state, uint32_t event, int32_t script_state);
typedef struct z3_native_titles z3_native_titles;
z3_native_titles *z3_native_titles_create(const uint8_t *table, size_t length, const int32_t *states, const uint16_t *counts, size_t count);
void z3_native_titles_destroy(z3_native_titles *session);
bool z3_native_titles_records(const z3_native_titles *session, int32_t *states, uint16_t *counts, size_t count);
typedef bool (*z3_native_title_map_handler)(void *user, int32_t map);
typedef void (*z3_native_title_reward_handler)(void *user, uint8_t row, int16_t item_id, uint8_t quality);
bool z3_native_titles_dispatch(z3_native_titles *session, int32_t kind, int32_t target, bool script_top_present, z3_native_title_map_handler map_handler, z3_native_title_reward_handler reward_handler, void *user, int32_t *last_completed);
typedef struct {
    int32_t hp, max_hp, sp, max_sp;
    uint32_t action, frame, death_phase;
    int32_t reaction_height;
} z3_native_mob_combat_state_t;
typedef enum {
    Z3_COMBAT_NOT_INITIALIZED = 0,
    Z3_COMBAT_READY = 1,
    Z3_COMBAT_MISSING_DATA = 2,
    Z3_COMBAT_UNSUPPORTED_RESTORE = 3,
    Z3_COMBAT_UNSUPPORTED_CONTEXT = 4
} z3_native_combat_support_t;
typedef struct z3_native_combat_event z3_native_combat_event;
typedef struct {
    uint64_t contact, generation;
    uint32_t record;
    int32_t nominal_damage, applied_damage, hp_after;
    uint32_t critical, receive_accepted, became_dead;
} z3_native_combat_damage_t;
bool z3_native_combat_event_damage(const z3_native_combat_event *event, z3_native_combat_damage_t *output);
typedef enum {
    Z3_COMBAT_EVENT_EMPTY = 0,
    Z3_COMBAT_EVENT_UNSUPPORTED = 1,
    Z3_COMBAT_EVENT_CONTACT_DAMAGE = 2,
    Z3_COMBAT_EVENT_CONTACT_RESULT = 3,
    Z3_COMBAT_EVENT_HIT_FX = 4,
    Z3_COMBAT_EVENT_DEATH_QUEUED = 5,
    Z3_COMBAT_EVENT_DEATH_DROP = 6,
    Z3_COMBAT_EVENT_DEATH_FINALIZED = 7,
    Z3_COMBAT_EVENT_REWARDS_APPLIED = 8
} z3_native_combat_event_kind_t;
z3_native_combat_event *z3_native_engine_pop_combat_event(z3_native_engine *engine);
void z3_native_combat_event_destroy(z3_native_combat_event *event);
uint32_t z3_native_combat_event_kind(const z3_native_combat_event *event);
typedef bool (*z3_native_raw_condition_handler)(void *user, uint8_t kind, int16_t target);
uint32_t z3_native_engine_combat_support(const z3_native_engine *engine);
bool z3_native_engine_set_fairy_quest_state(z3_native_engine *engine, int8_t state);
bool z3_native_engine_set_combat_viewport(z3_native_engine *engine, float x, float y, int32_t width, int32_t height);
uint32_t z3_native_engine_initialize_fresh_combat(z3_native_engine *engine, bool fairy_present, int32_t graphics_quality);
bool z3_native_engine_load_combat_tables(z3_native_engine *engine, const uint8_t *chars, size_t chars_len, const uint8_t *balance, size_t balance_len, const uint8_t *maps, size_t maps_len);
bool z3_native_engine_load_mob_animation(z3_native_engine *engine, uint16_t sprite_id, const uint8_t *data, size_t len);
bool z3_native_engine_mob_combat_state(const z3_native_engine *engine, uint32_t record, z3_native_mob_combat_state_t *output);
typedef struct {
    uint32_t pza_action, frame, frame_count, combo, basic_active, contact_armed, pending;
    uint64_t commit_id;
} z3_native_player_attack_state_t;
bool z3_native_engine_load_player_attack_data(z3_native_engine *engine, const uint8_t *pc_new, size_t new_len, const uint8_t *pc_action, size_t action_len, const uint8_t *pza, size_t pza_len, uint8_t player_class);
bool z3_native_engine_player_attack_state(const z3_native_engine *engine, z3_native_player_attack_state_t *output);
bool z3_native_engine_attack_input_at(z3_native_engine *engine, bool pressed, uint64_t timestamp_ms);
bool z3_native_engine_set_ordinary_attack_context(z3_native_engine *engine, bool battle_map, bool input_enabled, bool animation_enabled);
typedef struct z3_native_particle z3_native_particle;
typedef struct { int32_t x, y, strength; uint16_t bitmap, mode; } z3_native_particle_draw_t;
z3_native_particle *z3_native_particle_create(const uint8_t *data, size_t len);
typedef struct z3_native_hit_line z3_native_hit_line;
size_t z3_native_combat_event_hit_line_count(const z3_native_combat_event *event);
z3_native_hit_line *z3_native_combat_event_create_hit_line(const z3_native_combat_event *event, size_t index);
typedef struct { int32_t x0, y0, x1, y1; uint32_t argb; } z3_native_hit_line_draw_t;
z3_native_hit_line *z3_native_hit_line_create(int16_t x, int16_t y, int32_t hit_height, int16_t angle, uint8_t shift, int32_t budget, int16_t length, int16_t thickness);
void z3_native_hit_line_destroy(z3_native_hit_line *line);
bool z3_native_hit_line_step(z3_native_hit_line *line, uint8_t application_byte_24, int32_t script_manager_state);
size_t z3_native_hit_line_draws(const z3_native_hit_line *line, int16_t camera_x, int16_t camera_y, int16_t height_offset, z3_native_hit_line_draw_t *output, size_t capacity);
void z3_native_particle_destroy(z3_native_particle *particle);
size_t z3_native_particle_draws(const z3_native_particle *particle, int16_t camera_x, int16_t camera_y, z3_native_particle_draw_t *output, size_t capacity);
bool z3_native_particle_step(z3_native_particle *particle, z3_native_engine *engine, int16_t camera_x, int16_t camera_y, size_t *pool_available);
bool z3_native_engine_seed_gameplay_rng(z3_native_engine *engine, uint32_t seed);
bool z3_native_engine_direction_input_at(z3_native_engine *engine, float x, float y, uint64_t timestamp_ms);
bool z3_native_engine_restore_direction_input_at(z3_native_engine *engine, float x, float y, uint64_t timestamp_ms);
bool z3_native_engine_cancel_direction_input(z3_native_engine *engine);
uint8_t z3_native_engine_player_surface_attribute(const z3_native_engine *engine);
uint8_t z3_native_engine_actor_surface_attribute(const z3_native_engine *engine, uint32_t selector);
bool z3_native_engine_actor_is_flying(const z3_native_engine *engine, uint32_t selector, const uint8_t *table_data, size_t table_len);
int32_t z3_native_engine_actor_shadow_frame(const z3_native_engine *engine, uint32_t selector, const uint8_t *table_data, size_t table_len);
typedef struct { int32_t hp, max_hp, sp, max_sp; } z3_native_player_resources_t;
bool z3_native_engine_resources(const z3_native_engine *engine, z3_native_player_resources_t *output);
bool z3_native_engine_load_player_stat_tables(z3_native_engine *engine, const uint8_t *new_data, size_t new_len, const uint8_t *up_data, size_t up_len);
bool z3_native_engine_initialize_resources(z3_native_engine *engine, uint8_t player_class);

typedef struct {
    z3_native_u32 screen;
    z3_native_u32 clock_ms;
    z3_native_u32 attack_timer_ms;
    float player_x;
    float player_y;
    float input_x;
    float input_y;
    z3_native_u32 motion;
    z3_native_u32 direction;
    z3_native_u32 motion_frame;
    z3_native_u32 walk_phase_ms;
    float world_width;
    float world_height;
    z3_native_u32 has_map;
    z3_native_u32 map_id;
    z3_native_u32 entity_count;
    z3_native_u32 has_script;
    z3_native_u32 script_pc;
    z3_native_u32 script_len;
} z3_native_engine_snapshot_t;

typedef struct {
    z3_native_u32 kind;
    z3_native_u32 value0;
    z3_native_u32 value1;
    float x;
    float y;
} z3_native_engine_event_t;

z3_native_engine *z3_native_engine_create(void);
void z3_native_engine_destroy(z3_native_engine *engine);
bool z3_native_engine_command(z3_native_engine *engine,
                              z3_native_u32 kind,
                              float x,
                              float y,
                              float width,
                              float height);
void z3_native_engine_tick(z3_native_engine *engine, z3_native_u32 delta_ms);
bool z3_native_engine_snapshot(const z3_native_engine *engine,
                               z3_native_engine_snapshot_t *snapshot);
bool z3_native_engine_pop_event(z3_native_engine *engine,
                                z3_native_engine_event_t *event);
z3_native_u32 z3_native_engine_pending_event_count(const z3_native_engine *engine);
void z3_native_engine_set_motion_frame_counts(z3_native_engine *engine,
                                              z3_native_u32 idle,
                                              z3_native_u32 walk,
                                              z3_native_u32 attack);
bool z3_native_engine_load_map(z3_native_engine *engine,
                               const z3_native_byte *data,
                               size_t data_len,
                               z3_native_u32 map_id);
bool z3_native_engine_load_script(z3_native_engine *engine,
                                  const z3_native_byte *data,
                                  size_t data_len);
bool z3_native_engine_load_map_script_spawn(z3_native_engine *engine,
                                            const z3_native_byte *data,
                                            size_t data_len);

typedef struct {
    z3_native_u32 kind;
    z3_native_u32 layer;
    z3_native_u32 sprite_id;
    z3_native_u32 variant;
    float x;
    float y;
    float anchor_x;
    float anchor_y;
} z3_native_map_placement_t;

z3_native_u32 z3_native_map_placement_count(const z3_native_byte *map_data,
                                            size_t map_len,
                                            z3_native_u32 kind);
bool z3_native_map_placement_at(const z3_native_byte *map_data,
                                size_t map_len,
                                z3_native_u32 kind,
                                z3_native_u32 index,
                                z3_native_map_placement_t *out);

typedef struct {
    z3_native_u32 category;
    z3_native_u32 table_id;
    z3_native_u32 direction;
    z3_native_u32 height;
    z3_native_u32 initially_hidden;
} z3_native_map_character_state_t;

bool z3_native_map_character_state(const z3_native_byte *map_data,
                                    size_t map_len,
                                    z3_native_u32 index,
                                    z3_native_map_character_state_t *out);

typedef struct {
    z3_native_u32 sprite_id;
    z3_native_u32 direction;
    z3_native_u32 height;
    z3_native_u32 visible;
    float x;
    float y;
} z3_native_npc_snapshot_t;
z3_native_u32 z3_native_engine_npc_count(const z3_native_engine *engine);
bool z3_native_engine_facing_npc_base_cell(const z3_native_engine *engine, uint8_t runtime_layer, uint16_t *npc_id);
bool z3_native_engine_player_exit(const z3_native_engine *engine, uint32_t *exit_index, uint16_t *map_id);
bool z3_native_engine_load_script_destination(z3_native_engine *engine, const uint8_t *bytes, size_t length, uint16_t map, uint8_t x, uint8_t y, uint8_t facing);
bool z3_native_engine_load_exit(z3_native_engine *engine, uint32_t exit_index, const uint8_t *bytes, size_t length, uint16_t map_id);
bool z3_native_engine_set_scripted_spawn(z3_native_engine *engine, uint32_t cell_x, uint32_t cell_y, uint32_t facing);
bool z3_native_engine_npc_snapshot(const z3_native_engine *engine, z3_native_u32 selector, z3_native_npc_snapshot_t *out);
bool z3_native_engine_actor_snapshot(const z3_native_engine *engine, z3_native_u32 selector, z3_native_npc_snapshot_t *out);
uint32_t z3_native_engine_group_walk_status(const z3_native_engine *engine);
bool z3_native_engine_actor_is_walking(const z3_native_engine *engine, uint32_t actor);

size_t z3_native_minimap_rgba(const z3_native_byte *map_data,
                              size_t map_len,
                              z3_native_byte *output,
                              size_t output_len,
                              z3_native_u32 *width,
                              z3_native_u32 *height);
z3_native_u32 z3_native_engine_spawn_entity(z3_native_engine *engine,
                                            float x,
                                            float y);
bool z3_native_engine_despawn_entity(z3_native_engine *engine, z3_native_u32 handle);
size_t z3_native_engine_save_size(const z3_native_engine *engine);
size_t z3_native_engine_save(const z3_native_engine *engine,
                             z3_native_byte *output,
                             size_t output_len);
bool z3_native_engine_load(z3_native_engine *engine,
                           const z3_native_byte *data,
                           size_t data_len);

typedef struct {
    uint32_t kind;
    uint32_t actor;
    uint32_t value0;
    uint32_t value1;
    uint32_t value2;
    uint32_t value3;
    uint32_t dialogue_index;
    uint32_t text_length;
} z3_native_script_event_t;

typedef struct z3_native_script_player z3_native_script_player;
bool z3_native_script_player_take_world_effect_flags(z3_native_script_player *player, uint8_t *flags);
typedef struct { uint32_t kind, table_id, direction; int32_t expression; } z3_native_dialogue_speaker_t;
bool z3_native_dialogue_speaker(const z3_native_script_player *player, const z3_native_engine *engine, z3_native_dialogue_speaker_t *output);
z3_native_u32 z3_native_engine_apply_npc_script_events(z3_native_engine *engine, z3_native_script_player *player);
bool z3_native_engine_load_item_table(z3_native_engine *engine, const uint8_t *bytes, size_t length);
bool z3_native_engine_initialize_inventory(z3_native_engine *engine, const uint8_t *bytes, size_t length, uint8_t player_class);
bool z3_native_engine_load_npc_movement_table(z3_native_engine *engine, const uint8_t *bytes, size_t length);
bool z3_native_engine_load_monster_movement_table(z3_native_engine *engine, const uint8_t *bytes, size_t length);
uint32_t z3_native_engine_scripted_walk_actor(const z3_native_engine *engine);
uint32_t z3_native_engine_scripted_walk_status(const z3_native_engine *engine);
bool z3_native_engine_player_visible(const z3_native_engine *engine);
typedef struct z3_native_canvas z3_native_canvas;
z3_native_canvas *z3_native_canvas_create(uint32_t width, uint32_t height);
void z3_native_canvas_destroy(z3_native_canvas *canvas);
void z3_native_canvas_clear(z3_native_canvas *canvas, uint16_t color);
bool z3_native_canvas_ordinary_line(z3_native_canvas *canvas, int32_t x0, int32_t y0, int32_t x1, int32_t y1, uint32_t argb);
bool z3_native_canvas_blit(z3_native_canvas *canvas, const uint8_t *rgba, size_t length, uint32_t width, uint32_t height, int32_t x, int32_t y, uint8_t mode, uint32_t payload, bool flip_x, bool flip_y);
size_t z3_native_canvas_rgba(const z3_native_canvas *canvas, uint8_t *output, size_t capacity);
bool z3_native_canvas_screen_blend(z3_native_canvas *canvas, const z3_native_engine *engine);
typedef struct {
    uint32_t blend_color;
    uint32_t blend_strength;
    uint32_t transition_mode;
    uint32_t transition_color;
    uint32_t transition_phase;
    uint32_t transition_busy;
} z3_native_screen_effects_t;
bool z3_native_engine_screen_effects(const z3_native_engine *engine, z3_native_screen_effects_t *effects);
void z3_native_engine_transition_rendered(z3_native_engine *engine);
bool z3_native_canvas_screen_effects(z3_native_canvas *canvas, const z3_native_screen_effects_t *effects);

bool z3_native_engine_camera_position(const z3_native_engine *engine, float *x, float *y);
void z3_native_engine_finish_script_scene(z3_native_engine *engine);
uint32_t z3_native_engine_player_level(const z3_native_engine *engine);
z3_native_u32 z3_native_engine_apply_actor_script_events(z3_native_engine *engine, z3_native_script_player *player);

z3_native_script_player *z3_native_script_player_create(const z3_native_byte *script, size_t script_len,
                                                       const z3_native_byte *dialogue, size_t dialogue_len);
void z3_native_script_player_destroy(z3_native_script_player *player);
uint32_t z3_native_script_player_advance(z3_native_script_player *player, z3_native_script_event_t *event);
uint32_t z3_native_script_player_advance_with_flags(z3_native_script_player *player, const int8_t *flags, size_t flags_len, z3_native_script_event_t *event);
typedef struct NativeQuestSession z3_native_quests;
z3_native_quests *z3_native_quests_create(const uint8_t *quests, size_t quests_len, const uint8_t *summaries, size_t summaries_len, const uint8_t *details, size_t details_len, const uint8_t *completions, size_t completions_len);
void z3_native_quests_destroy(z3_native_quests *session);
size_t z3_native_quests_text(const z3_native_quests *session, uint16_t quest_id, uint32_t field, uint8_t *output, size_t capacity);
uint16_t z3_native_quests_map_start(const z3_native_quests *session, const uint8_t *game_data, size_t length, uint16_t map_id);
int32_t z3_native_quests_type(const z3_native_quests *session, uint16_t quest_id);
uint32_t z3_native_quests_consume_combat_event(z3_native_quests *session, z3_native_combat_event *event, z3_native_raw_condition_handler raw_handler, void *user, uint16_t *ready_quest_id);
uint32_t z3_native_quests_peek_mob_action(const z3_native_quests *session, uint16_t *value);
uint32_t z3_native_quests_pop_mob_action(z3_native_quests *session, uint16_t *value);
size_t z3_native_quests_format_ordinary_completion(const z3_native_quests *session, const z3_native_engine *engine, uint16_t quest_id, const uint8_t *code, size_t code_len, const uint8_t *items, size_t items_len, uint8_t *output, size_t capacity);
size_t z3_native_quests_format_body(const z3_native_quests *session, uint16_t quest_id, uint8_t phase, const uint8_t *code, size_t code_len, const uint8_t *npcs, size_t npcs_len, const uint8_t *item_name, size_t item_name_len, int32_t effective_xp, int32_t effective_gold, uint8_t *output, size_t capacity);
uint32_t z3_native_quests_respond_to_offer(z3_native_quests *session, uint16_t quest_id, uint16_t choice);
bool z3_native_quests_condition_event(z3_native_quests *session, uint8_t kind, uint16_t target_id, uint16_t *ready_quest_id);
int32_t z3_native_quests_minimap_image(const z3_native_quests *session, const uint8_t *npc_data, size_t length, uint16_t npc_id, uint32_t game_mode);
int32_t z3_native_quests_actor_minimap_image(const z3_native_quests *session, const z3_native_engine *engine, uint32_t selector, const uint8_t *npc_data, size_t length, uint32_t game_mode);
uint32_t z3_native_quests_npc_selection(const z3_native_quests *session, const uint8_t *npc_data, size_t length, uint16_t npc_id, uint16_t *quest_id);
int32_t z3_native_quests_talk(z3_native_quests *session, const uint8_t *npc_data, size_t length, uint16_t npc_id, uint32_t game_mode, uint16_t *quest_id);
bool z3_native_quests_claim_scalar(z3_native_quests *session, z3_native_engine *engine, uint16_t quest_id, uint16_t *next_quest_id);
bool z3_native_quests_claim_reward(z3_native_quests *session, z3_native_engine *engine, uint16_t quest_id, uint16_t *next_quest_id);
int32_t z3_native_quests_map_gate(const z3_native_quests *session, const uint8_t *map_data, size_t length, uint16_t map_id);
size_t z3_native_quests_save(const z3_native_quests *session, uint8_t *output, size_t capacity);
bool z3_native_quests_load(z3_native_quests *session, const uint8_t *bytes, size_t length);
bool z3_native_quests_states(const z3_native_quests *session, uint8_t *output, size_t capacity);
uint32_t z3_native_script_player_advance_with_quests(z3_native_script_player *player, const uint8_t *states, size_t states_len, z3_native_script_event_t *event);
uint32_t z3_native_script_player_advance_with_engine_quests(z3_native_script_player *player, z3_native_engine *engine, const uint8_t *states, size_t states_len, z3_native_script_event_t *event);
size_t z3_native_script_player_text_length(z3_native_script_player *player);
size_t z3_native_script_player_text_copy(z3_native_script_player *player, z3_native_byte *output, size_t capacity);
size_t z3_native_script_player_name_copy(const z3_native_script_player *player, z3_native_byte *output, size_t capacity);
uint32_t z3_native_script_player_program_counter(z3_native_script_player *player);
size_t z3_native_script_player_event_count(const z3_native_script_player *player);
size_t z3_native_script_player_consume_events(z3_native_script_player *player, size_t count);
bool z3_native_script_player_event(const z3_native_script_player *player, size_t index,
                                   z3_native_script_event_t *event, uint32_t *opcode);
size_t z3_native_script_player_event_operands(const z3_native_script_player *player, size_t index,
                                             uint32_t *output, size_t capacity);
size_t z3_native_script_player_event_text_copy(const z3_native_script_player *player, size_t index,
                                              z3_native_byte *output, size_t capacity);


uint32_t z3_native_script_event_count(const z3_native_byte *script_data,
                                      size_t script_len,
                                      const z3_native_byte *dialogue_data,
                                      size_t dialogue_len);
bool z3_native_script_event_info(const z3_native_byte *script_data,
                                 size_t script_len,
                                 const z3_native_byte *dialogue_data,
                                 size_t dialogue_len,
                                 uint32_t event_index,
                                 z3_native_script_event_t *event);
size_t z3_native_script_event_text_copy(const z3_native_byte *script_data,
                                        size_t script_len,
                                        const z3_native_byte *dialogue_data,
                                        size_t dialogue_len,
                                        uint32_t event_index,
                                        z3_native_byte *output,
                                        size_t output_len);

typedef struct z3_native_scheduler z3_native_scheduler;
z3_native_scheduler *z3_native_scheduler_create(uint64_t deadline_ms);
void z3_native_scheduler_destroy(z3_native_scheduler *scheduler);
bool z3_native_scheduler_begin(z3_native_scheduler *scheduler, uint64_t now_ms);
bool z3_native_scheduler_finish(z3_native_scheduler *scheduler, uint64_t now_ms, uint32_t period_ms, uint64_t *deadline_ms);
void z3_native_engine_tick_original_update(z3_native_engine *engine, uint32_t period_ms);
