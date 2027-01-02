package com.minh.mikumusic;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.room.*;
import java.util.*;

@Database(entities = {LibraryDatabase.Track.class, LibraryDatabase.Playlist.class, LibraryDatabase.PlaylistTrack.class}, version = 1, exportSchema = false)
public abstract class LibraryDatabase extends RoomDatabase {
    public abstract LibraryDao library();

    @Entity(tableName = "tracks", indices = {@Index(value = {"sourceType", "sourceUri"}, unique = true)})
    public static class Track {
        @PrimaryKey @NonNull public String id = UUID.randomUUID().toString();
        @NonNull public String title = "";
        @NonNull public String artist = "";
        public long durationMs;
        @NonNull public String sourceType = "local";
        @NonNull public String sourceUri = "";
        @Nullable public String filePath;
        @Ignore public boolean offlineCached;
        @Ignore public boolean computeOffline() {
            offlineCached = filePath != null && new java.io.File(filePath).isFile();
            return offlineCached;
        }
        @Ignore public boolean offline() { return filePath != null && new java.io.File(filePath).isFile(); }
    }

    @Entity(tableName = "playlists")
    public static class Playlist {
        @PrimaryKey @NonNull public String id = UUID.randomUUID().toString();
        @NonNull public String name = "";
    }

    @Entity(tableName = "playlist_tracks", primaryKeys = {"playlistId", "trackId"},
        foreignKeys = {
            @ForeignKey(entity = Playlist.class, parentColumns = "id", childColumns = "playlistId", onDelete = ForeignKey.CASCADE),
            @ForeignKey(entity = Track.class, parentColumns = "id", childColumns = "trackId", onDelete = ForeignKey.CASCADE)
        }, indices = {@Index("trackId")})
    public static class PlaylistTrack {
        @NonNull public String playlistId = "";
        @NonNull public String trackId = "";
        public int position;
    }

    @Dao public interface LibraryDao {
        @Query("SELECT * FROM tracks ORDER BY title COLLATE NOCASE, id") List<Track> tracks();
        @Query("SELECT * FROM tracks WHERE id=:id") Track track(String id);
        @Query("SELECT * FROM tracks WHERE sourceType=:type AND sourceUri=:uri LIMIT 1") Track findSource(String type, String uri);
        @Upsert void putTrack(Track track);
        @Query("UPDATE tracks SET filePath=:path WHERE id=:id") int setFile(String id, @Nullable String path);
        @Query("DELETE FROM tracks WHERE id=:id") void deleteTrack(String id);
        @Query("SELECT * FROM playlists ORDER BY name COLLATE NOCASE") List<Playlist> playlists();
        @Upsert void putPlaylist(Playlist playlist);
        @Query("DELETE FROM playlists WHERE id=:id") void deletePlaylist(String id);
        @Query("SELECT trackId FROM playlist_tracks WHERE playlistId=:id ORDER BY position") List<String> playlistTrackIds(String id);
        @Query("DELETE FROM playlist_tracks WHERE playlistId=:id") void clearPlaylist(String id);
        @Insert(onConflict = OnConflictStrategy.IGNORE) void putLink(PlaylistTrack link);
        @Transaction default void savePlaylist(Playlist playlist, List<String> ids) {
            if (playlist.name.trim().isEmpty()) throw new IllegalArgumentException("Tên playlist không được để trống");
            playlist.name = playlist.name.trim();
            putPlaylist(playlist); clearPlaylist(playlist.id);
            int position = 0;
            for (String id : new LinkedHashSet<>(ids)) {
                if (track(id) == null) continue;
                PlaylistTrack link = new PlaylistTrack();
                link.playlistId = playlist.id; link.trackId = id; link.position = position++;
                putLink(link);
            }
        }
    }
}
