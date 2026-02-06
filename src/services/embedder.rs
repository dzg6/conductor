// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Embedder service - singleton wrapper around fastembed
//!
//! Uses ONNX runtime for fast, local inference without API calls.
//! Default model: all-MiniLM-L6-v2 (384 dimensions, fast, good quality)

use anyhow::{Context, Result};
use fastembed::{EmbeddingModel, InitOptions, TextEmbedding};

/// Singleton service for generating text embeddings
///
/// Wraps fastembed with a cached ML model. The model is loaded once
/// and reused for all embedding requests.
pub struct EmbedderService {
    model: TextEmbedding,
    /// Embedding dimension (depends on model)
    #[allow(dead_code)]
    pub dimension: usize,
}

impl EmbedderService {
    /// Create a new embedder service with the default model (all-MiniLM-L6-v2)
    ///
    /// Downloads model on first use (~80MB), cached for subsequent runs.
    pub fn new() -> Result<Self> {
        Self::with_model(EmbeddingModel::AllMiniLML6V2)
    }

    /// Create an embedder service with a specific model
    pub fn with_model(model: EmbeddingModel) -> Result<Self> {
        let dimension = model_dimension(&model);

        let model = TextEmbedding::try_new(InitOptions::new(model).with_show_download_progress(true))
            .context("Failed to initialize embedding model")?;

        Ok(Self { model, dimension })
    }

    /// Generate embedding for a single text
    pub fn embed_one(&self, text: &str) -> Result<Vec<f32>> {
        let embeddings = self
            .model
            .embed(vec![text], None)
            .context("Failed to generate embedding")?;

        embeddings
            .into_iter()
            .next()
            .context("No embedding returned")
    }

    /// Generate embeddings for multiple texts (batched for efficiency)
    #[allow(dead_code)]
    pub fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(vec![]);
        }

        let texts: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        self.model
            .embed(texts, None)
            .context("Failed to generate embeddings")
    }

    /// Compute cosine similarity between two embeddings
    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }

        let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }

        dot / (norm_a * norm_b)
    }

    /// Find top-k most similar embeddings
    pub fn find_similar<'a>(
        query_embedding: &[f32],
        candidates: impl Iterator<Item = (usize, &'a [f32])>,
        top_k: usize,
    ) -> Vec<(usize, f32)> {
        let mut scores: Vec<(usize, f32)> = candidates
            .map(|(idx, emb)| (idx, Self::cosine_similarity(query_embedding, emb)))
            .collect();

        // Sort by similarity (descending)
        scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        scores.truncate(top_k);
        scores
    }
}

/// Get embedding dimension for a model
fn model_dimension(model: &EmbeddingModel) -> usize {
    match model {
        EmbeddingModel::AllMiniLML6V2 => 384,
        EmbeddingModel::AllMiniLML12V2 => 384,
        EmbeddingModel::BGESmallENV15 => 384,
        EmbeddingModel::BGEBaseENV15 => 768,
        EmbeddingModel::BGELargeENV15 => 1024,
        EmbeddingModel::NomicEmbedTextV1 => 768,
        EmbeddingModel::NomicEmbedTextV15 => 768,
        // Default fallback
        _ => 384,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity() {
        // Identical vectors should have similarity 1.0
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((EmbedderService::cosine_similarity(&a, &b) - 1.0).abs() < 0.001);

        // Orthogonal vectors should have similarity 0.0
        let c = vec![0.0, 1.0, 0.0];
        assert!((EmbedderService::cosine_similarity(&a, &c)).abs() < 0.001);

        // Opposite vectors should have similarity -1.0
        let d = vec![-1.0, 0.0, 0.0];
        assert!((EmbedderService::cosine_similarity(&a, &d) + 1.0).abs() < 0.001);
    }
}