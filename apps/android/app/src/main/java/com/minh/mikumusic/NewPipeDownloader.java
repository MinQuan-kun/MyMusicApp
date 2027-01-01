package com.minh.mikumusic;

import java.io.*;
import java.util.*;
import java.util.concurrent.TimeUnit;
import okhttp3.*;
import org.schabi.newpipe.extractor.downloader.Downloader;
import org.schabi.newpipe.extractor.downloader.Request;
import org.schabi.newpipe.extractor.downloader.Response;

public final class NewPipeDownloader extends Downloader {
    private final OkHttpClient client = new OkHttpClient.Builder()
        .connectTimeout(15,TimeUnit.SECONDS).readTimeout(25,TimeUnit.SECONDS).callTimeout(45,TimeUnit.SECONDS).build();
    @Override public Response execute(Request request) throws IOException {
        okhttp3.Request.Builder builder = new okhttp3.Request.Builder().url(request.url());
        for (Map.Entry<String,List<String>> h : request.headers().entrySet()) {
            for (String value : h.getValue()) builder.addHeader(h.getKey(),value);
        }
        if (!request.headers().containsKey("User-Agent")) builder.header("User-Agent", "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36");
        byte[] data = request.dataToSend();
        RequestBody body = data != null ? RequestBody.create(data,null) : null;
        if (body == null && Arrays.asList("POST","PUT","PATCH").contains(request.httpMethod())) body = RequestBody.create(new byte[0],null);
        builder.method(request.httpMethod(),body);
        try (okhttp3.Response response = client.newCall(builder.build()).execute()) {
            if (response.code() == 429) throw new IOException("YouTube giới hạn truy cập; hãy thử lại sau");
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            if (response.body() != null) {
                try (InputStream input = response.body().byteStream()) {
                    byte[] buffer = new byte[16384]; int n;
                    while ((n = input.read(buffer)) != -1) {
                        if (output.size() + n > 8 * 1024 * 1024) throw new IOException("Phản hồi nguồn quá lớn");
                        output.write(buffer,0,n);
                    }
                }
            }
            return new Response(response.code(),response.message(),response.headers().toMultimap(),output.toString("UTF-8"),response.request().url().toString());
        }
    }
}
